use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{AlternativeCostKind, CastRequest};
use crate::game::effect::Filter;
use crate::game::event::object_matches_filters;
use crate::game::mana::ManaSymbol;
use crate::game::state::GameState;

use super::super::legality::{hand_exile_candidates, illegal};
use super::super::ActionError;
use super::ask::{ask_hand_exile, ask_sacrifice};
use super::payment::ChosenCosts;
use super::{Step, INVALID_HAND_EXILE, INVALID_SACRIFICE, NO_CARD_WITH_MANA_VALUE_X};

/// CR 701.21a: the permanents the caster sacrifices for the cost.
pub(super) fn choose_sacrifice(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    costs: &ChosenCosts,
) -> Step<Vec<ObjectId>> {
    let Some((count, filters)) = costs.sacrifice() else {
        return Ok(ControlFlow::Continue(vec![]));
    };
    let candidates = sacrifice_candidates(state, player_id, filters);
    Ok(match &request.sacrificed {
        Some(chosen) => {
            check_sacrifice(chosen, &candidates, count)?;
            ControlFlow::Continue(chosen.clone())
        }
        None => {
            ask_sacrifice(state, player_id, request.clone(), &candidates, count);
            ControlFlow::Break(())
        }
    })
}

/// CR 701.21a: a player sacrifices only permanents they control.
pub(crate) fn sacrifice_candidates(
    state: &GameState,
    player_id: &str,
    filters: &[Filter],
) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
                && object_matches_filters(state, *object_id, filters)
        })
        .collect()
}

fn check_sacrifice(
    chosen: &[ObjectId],
    candidates: &[ObjectId],
    count: u32,
) -> Result<(), ActionError> {
    let all_valid = chosen.iter().enumerate().all(|(position, object_id)| {
        candidates.contains(object_id) && !chosen[..position].contains(object_id)
    });
    if !all_valid || chosen.len() != count as usize {
        return Err(illegal(INVALID_SACRIFICE));
    }
    Ok(())
}

/// The card the caster exiles from their hand for the cost.
pub(super) fn choose_hand_exile(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    costs: &ChosenCosts,
    definition: &CardDefinition,
) -> Step<Vec<ObjectId>> {
    let Some((colors, count)) = costs.hand_exile() else {
        return Ok(ControlFlow::Continue(vec![]));
    };
    let mut candidates = hand_exile_candidates(state, player_id, request.object_id, colors);
    if let Some(x) = request.x.filter(|_| exiles_mana_value_x(definition, costs)) {
        candidates.retain(|card| state.mana_value(*card) == x);
        if candidates.len() < count as usize {
            return Err(illegal(NO_CARD_WITH_MANA_VALUE_X));
        }
    }
    Ok(match &request.cost_objects {
        Some(chosen) => {
            let valid = chosen.len() == count as usize
                && chosen.iter().enumerate().all(|(position, card)| {
                    candidates.contains(card) && !chosen[..position].contains(card)
                });
            if !valid {
                return Err(illegal(INVALID_HAND_EXILE));
            }
            ControlFlow::Continue(chosen.clone())
        }
        None => {
            ask_hand_exile(state, player_id, request.clone(), &candidates, count);
            ControlFlow::Break(())
        }
    })
}

/// CR 107.3a: a pitch cost of a spell with {X} in its mana cost exiles a
/// card with mana value X, such as Disrupting Shoal's "exile a blue card
/// with mana value X from your hand". Without an announced X, the exiled
/// card's mana value is X.
pub(super) fn exiles_mana_value_x(definition: &CardDefinition, costs: &ChosenCosts) -> bool {
    costs
        .alternative
        .is_some_and(|cost| cost.kind == AlternativeCostKind::Pitch)
        && definition
            .mana_cost
            .as_ref()
            .is_some_and(|cost| cost.symbols.contains(&ManaSymbol::X))
}
