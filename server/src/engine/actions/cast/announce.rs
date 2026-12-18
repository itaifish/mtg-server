use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{CastRequest, CastingRules, ExileRequirement, Modes};
use crate::game::mana::{ManaCost, ManaSymbol, SymbolPayment};
use crate::game::state::GameState;

use super::checks::check_fuse_zone;
use super::cost::NOT_ENOUGH_MANA;
use crate::engine::actions::legality::{castable_ways, castable_ways_in_resolution, illegal};
use crate::engine::actions::ActionError;

use super::ask::{
    ask_casualty, ask_cost_objects, ask_life_x, ask_modes, ask_optional_costs, ask_replicate,
    ask_way, ask_x,
};
use super::checks::{check_cost_objects, check_modes};
use super::cost::announced_x;
use super::optional_cost::CastShape;
use super::payment::ChosenCosts;
use super::reduction_exile::choose_reduction_exile;
use super::resolution_mana::Reach;
use super::sacrifice::choose_hand_exile;
use super::spectacle::ways_as_requested;
use super::{
    Choices, Step, INVALID_COST_OBJECTS, INVALID_OPTIONAL_COST, OPTIONAL_COSTS_UNPAID,
    REPEATED_OPTIONAL_COST, WAY_NOT_AVAILABLE,
};

/// CR 601.2b: the alternative cost, the modes, and the optional costs.
pub(super) fn make_choices(
    state: &mut GameState,
    player_id: &str,
    request: &mut CastRequest,
    definition: &CardDefinition,
) -> Step<Choices> {
    let object_id = request.object_id;
    let ways = if request.in_resolution {
        castable_ways_in_resolution(state, player_id, object_id)?
    } else {
        castable_ways(state, player_id, object_id)?
    };
    let rules = &definition.casting;
    let ways = ways_as_requested(request, rules, ways);

    let way = match request.way {
        Some(way) if ways.contains(&way) => way,
        Some(_) => return Err(illegal(WAY_NOT_AVAILABLE)),
        None if ways.len() == 1 => ways[0],
        None => {
            ask_way(state, player_id, request.clone(), definition, ways);
            return Ok(ControlFlow::Break(()));
        }
    };
    request.way = Some(way);

    let modes = match (&rules.modes, &request.modes) {
        (None, _) => vec![],
        (Some(modes), Some(chosen)) => {
            check_modes(modes, chosen)?;
            check_fuse_zone(state, rules, object_id, chosen)?;
            Modes::in_printed_order(chosen)
        }
        (Some(modes), None) => {
            ask_modes(state, player_id, request.clone(), modes)?;
            return Ok(ControlFlow::Break(()));
        }
    };

    let optional_costs = match &request.optional_costs {
        Some(chosen) => check_optional_costs(rules, chosen)?,
        None => {
            // CR 608.2g: the engine activates the mana abilities for a cast
            // in a resolution. The offer reads the same abilities.
            let reach = if request.in_resolution {
                Reach::Automatic
            } else {
                Reach::Any
            };
            let shape = CastShape { way, modes: &modes };
            let payable: Vec<u32> = state
                .payable_optional_costs(player_id, object_id, shape, reach)
                .into_iter()
                .map(|offer| offer.index)
                .collect();
            if !payable.is_empty() {
                ask_optional_costs(state, player_id, request.clone(), rules, payable);
                return Ok(ControlFlow::Break(()));
            }
            vec![]
        }
    };

    let casualty = if !rules.casualty || request.casualty_considered {
        request.casualty
    } else if let Some(casualty) = request.casualty {
        request.casualty_considered = true;
        Some(casualty)
    } else {
        ask_casualty(state, player_id, request.clone());
        return Ok(ControlFlow::Break(()));
    };

    let replicate = match (&rules.replicate, request.replicate) {
        (None, _) => 0,
        (Some(_), Some(times)) => times,
        (Some(cost), None) => {
            ask_replicate(state, player_id, request.clone(), cost);
            return Ok(ControlFlow::Break(()));
        }
    };

    Ok(ControlFlow::Continue(Choices {
        way,
        modes,
        optional_costs,
        replicate,
        casualty,
    }))
}

pub(super) fn optional_costs_unpaid(error: ActionError, optional_costs: &[u32]) -> ActionError {
    match error {
        ActionError::Illegal(reason) if reason == NOT_ENOUGH_MANA && !optional_costs.is_empty() => {
            illegal(OPTIONAL_COSTS_UNPAID)
        }
        error => error,
    }
}

/// CR 601.2b: every index names an optional additional cost of the card,
/// and no cost is named twice. Returns the costs in the order of the card.
/// The payment sent with the cast pays for the announced costs, so they
/// are not checked against the mana sources here.
pub(super) fn check_optional_costs(
    rules: &CastingRules,
    chosen: &[u32],
) -> Result<Vec<u32>, ActionError> {
    let optional = |index: &u32| {
        rules
            .additional_costs
            .get(*index as usize)
            .is_some_and(|cost| cost.optional)
    };
    if !chosen.iter().all(optional) {
        return Err(illegal(INVALID_OPTIONAL_COST));
    }
    let mut ordered = chosen.to_vec();
    ordered.sort_unstable();
    if ordered.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(illegal(REPEATED_OPTIONAL_COST));
    }
    Ok(ordered)
}

/// CR 601.2h: the cards the caster exiles for the chosen costs. The cards
/// of a spell that `has_delve` are for delve, which waits for the total
/// cost.
pub(super) fn choose_cost_objects(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    costs: &ChosenCosts,
    definition: &CardDefinition,
    has_delve: bool,
) -> Step<Vec<ObjectId>> {
    if costs.hand_exile().is_some() {
        return choose_hand_exile(state, player_id, request, costs, definition);
    }
    if let Some((colors, _)) = costs.hand_exile_for_reduction() {
        return choose_reduction_exile(state, player_id, request, colors);
    }
    // CR 701.9a: the cards a discard cost names are chosen by
    // `choose_discard`.
    if costs.discard().is_some() {
        return Ok(ControlFlow::Continue(vec![]));
    }
    match costs.exile_requirement() {
        Some(requirement) => choose_exiled_cards(state, player_id, request, requirement),
        None if has_delve => Ok(ControlFlow::Continue(vec![])),
        None => no_cost_objects(request),
    }
}

/// The cards from the graveyard that meet `requirement`, from the cast or
/// from a decision.
pub(super) fn choose_exiled_cards(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    requirement: ExileRequirement,
) -> Step<Vec<ObjectId>> {
    Ok(match &request.cost_objects {
        Some(objects) => {
            check_cost_objects(state, player_id, request.object_id, objects, requirement)?;
            ControlFlow::Continue(objects.clone())
        }
        None => {
            ask_cost_objects(state, player_id, request.clone(), requirement);
            ControlFlow::Break(())
        }
    })
}

/// A cast names no cards to exile when no cost exiles cards.
pub(super) fn no_cost_objects(request: &CastRequest) -> Step<Vec<ObjectId>> {
    match &request.cost_objects {
        Some(objects) if !objects.is_empty() => Err(illegal(INVALID_COST_OBJECTS)),
        _ => Ok(ControlFlow::Continue(vec![])),
    }
}

pub(super) fn announce_x(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    base: &ManaCost,
    explicit: Option<&[SymbolPayment]>,
    announces_x: bool,
) -> Step<u32> {
    let has_x = announces_x || base.symbols.contains(&ManaSymbol::X);
    Ok(match announced_x(base, explicit, request.x)? {
        _ if !has_x => ControlFlow::Continue(0),
        Some(x) => ControlFlow::Continue(x),
        None => {
            if announces_x && !base.symbols.contains(&ManaSymbol::X) {
                ask_life_x(state, player_id, request.clone());
            } else {
                ask_x(state, player_id, request.clone(), base);
            }
            ControlFlow::Break(())
        }
    })
}
