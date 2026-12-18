use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{
    effect_as_cast, AdditionalCost, CastChoice, CastRequest, CastWay, CastingRules,
    ExileRequirement, Modes,
};
use crate::game::continuous::CastRecord;
use crate::game::effect::extended::{target_requirements_as_cast, ExtendedEffect};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::{target_requirements, Effect};
use crate::game::event::{object_matches_filters, GameEvent, PendingTrigger};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::{DecisionAnswer, GameState};

use super::legality::{
    castable_ways, castable_ways_in_resolution, check_target_count, check_targets_from,
    fewest_effect_targets, illegal, retrace_applies, validate_player, NOT_ENOUGH_LIFE,
};
use super::{check_state_and_triggers, ActionError};

mod ask;
mod checks;
mod convoke;
mod cost;
mod delve;
mod discard;
mod improvise;
mod optional_cost;
mod payment;
mod reduction_exile;
mod resolution_mana;
mod sacrifice;
mod spectacle;
mod splice;
mod splice_targets;
mod targets;
#[cfg(test)]
mod tests_bestow_from_pool;
#[cfg(test)]
mod tests_discard_replacement;
#[cfg(test)]
mod tests_march_floor;
#[cfg(test)]
mod tests_optional_cost_announced;
#[cfg(test)]
mod tests_optional_cost_repeats;
#[cfg(test)]
mod tests_resolution_mana;
#[cfg(test)]
mod tests_resolution_optional_cost;
#[cfg(test)]
mod tests_review9_delve;
#[cfg(test)]
mod tests_splice_offer;
#[cfg(test)]
mod tests_target_reduction;
#[cfg(test)]
mod tests_x;
#[cfg(test)]
mod tests_x_announced;

pub(super) use checks::check_fuse_zone;
pub(crate) use cost::{automatic_payment, NOT_ENOUGH_MANA};
#[cfg(test)]
pub(crate) use cost::{UNEQUAL_X, X_NOT_PAID};
#[cfg(test)]
pub(crate) use discard::INVALID_DISCARD;
pub(crate) use discard::{discard_candidates, land_discard_candidates};
pub(crate) use optional_cost::OptionalCostOffer;
pub(crate) use payment::cost_to_cast;
pub(crate) use sacrifice::sacrifice_candidates;
#[cfg(test)]
pub(crate) use splice::{splice_candidates, INVALID_SPLICE};

use ask::{
    ask_casualty, ask_cost_objects, ask_life_x, ask_modes, ask_optional_costs, ask_replicate,
    ask_way, ask_x,
};
use checks::{check_cost_objects, check_modes};
use convoke::choose_convoke;
use cost::{
    announced_x, colored_mana_spent, colors_spent, generic_mana, mana_spent, reduce_generic,
    x_as_generic,
};
use delve::{choose_delve, delve_applies};
use discard::choose_discard;
use improvise::choose_improvise;
use optional_cost::CastShape;
use payment::{
    add_replicate_costs, base_cost, pay_cost, plan_payment, total_from_pool, ChosenCosts,
    CostObjects, GenericOff, Payment,
};
use reduction_exile::{choose_reduction_exile, reduction_for};
use resolution_mana::{tap_sources_for, Reach};
use sacrifice::{choose_hand_exile, choose_sacrifice};
use spectacle::{definition_as_requested, ways_as_requested};
use splice::{add_splice_costs, choose_splice, with_spliced_effects};
use splice_targets::ask_spliced_targets;
use targets::mode_targets;

pub(crate) const WAY_NOT_AVAILABLE: &str = "the card can't be cast that way now";
pub(crate) const INVALID_MODES: &str = "the chosen modes are not a legal choice for this spell";
pub(crate) const INVALID_OPTIONAL_COST: &str = "the card has no such optional cost";
pub(crate) const REPEATED_OPTIONAL_COST: &str = "an optional cost can be chosen only once";
pub(crate) const OPTIONAL_COSTS_UNPAID: &str =
    "not enough mana to pay the cost with the chosen optional costs";
pub(crate) const INVALID_COST_OBJECTS: &str = "the cards chosen for the cost can't pay it";
pub(crate) const TOO_MANY_TARGETS: &str = "a mode has more targets than it allows";
pub(crate) const INVALID_IMPROVISE: &str =
    "improvise taps untapped artifacts you control, at most one for each generic mana";
pub(crate) const INVALID_CONVOKE: &str =
    "convoke taps untapped creatures you control, each for one generic mana or one mana of its color";
pub(crate) const INVALID_SACRIFICE: &str =
    "the cost sacrifices that many different permanents you control that it allows";
pub(crate) const FREE_CAST_MANA_VALUE_TOO_HIGH: &str =
    "the spell's mana value is not less than the free cast allows";
pub(crate) const INVALID_HAND_EXILE: &str =
    "the cost exiles one other card of the right color from your hand";
pub(crate) const NO_CARD_WITH_MANA_VALUE_X: &str =
    "no other card of the right color in your hand has a mana value equal to the announced X";
const CASUALTY_TRIGGER: &str =
    "Casualty: copy this spell. The copy becomes a token that isn't legendary and has that much loyalty.";
const REPLICATE_TRIGGER: &str =
    "Replicate: copy this spell for each time its replicate cost was paid.";
const CASCADE_TRIGGER: &str = "Cascade: exile cards from the top of your library until you exile a nonland card that costs less. You may cast it without paying its mana cost. Put the exiled cards on the bottom in a random order.";
const STORM_TRIGGER: &str =
    "Storm: copy this spell for each spell cast before it this turn. You may choose new targets for the copies.";
const WRONG_CAST_ANSWER: &str = "the answer does not fit the choice of the spell being cast";
pub(crate) const FUSE_ONLY_FROM_HAND: &str = "both halves can be cast together only from the hand";
pub(crate) const INVALID_CASUALTY: &str = "that creature cannot be sacrificed for casualty";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CastProgress {
    /// The spell is on the stack.
    Cast,
    /// The game waits on `GameState::pending_decision` for the next choice
    /// of the caster.
    AwaitsChoice,
}

/// CR 601.2: casts the card for its mana cost, with one payment per symbol
/// of the cost. A card that gives its caster a choice (an alternative
/// cost, modes, an optional cost) asks for it with a decision. The tests
/// cast most spells this way.
#[cfg(test)]
pub fn cast_spell(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    mana_payment: &[SymbolPayment],
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            payment: Some(mana_payment.to_vec()),
            targets: Some(targets),
            ..Default::default()
        },
    )
}

/// CR 601.2: casts a spell with the choices in `request`. The engine asks
/// for each choice that is missing with a decision, and then pays the cost
/// from the mana pool of the caster.
pub fn cast_spell_with(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let progress = advance_cast(state, player_id, request)?;
    state.record_action();
    if progress == CastProgress::Cast {
        check_state_and_triggers(state);
    }
    Ok(())
}

pub(super) fn answer_cast_choice(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    choice: CastChoice,
    answer: DecisionAnswer,
) -> Result<CastProgress, ActionError> {
    match (choice, answer) {
        (CastChoice::Way { ways }, DecisionAnswer::Modes(indexes)) => {
            request.way = indexes
                .first()
                .and_then(|index| ways.get(*index as usize))
                .copied();
        }
        (CastChoice::Modes, DecisionAnswer::Modes(indexes)) => request.modes = Some(indexes),
        (CastChoice::OfferedModes { offered }, DecisionAnswer::Modes(positions)) => {
            request.modes = Some(
                positions
                    .iter()
                    .filter_map(|position| offered.get(*position as usize))
                    .copied()
                    .collect(),
            );
        }
        (CastChoice::OptionalCosts { indexes }, DecisionAnswer::Modes(chosen)) => {
            request.optional_costs = Some(
                chosen
                    .iter()
                    .filter_map(|position| indexes.get(*position as usize))
                    .copied()
                    .collect(),
            );
        }
        (CastChoice::CostObjects, DecisionAnswer::Objects(targets)) => {
            request.cost_objects = Some(object_ids(&targets));
        }
        (CastChoice::X, DecisionAnswer::Number(x)) => request.x = Some(x),
        (CastChoice::ModeTargets, DecisionAnswer::Objects(targets)) => {
            request.mode_targets.push(targets);
        }
        (CastChoice::Improvise, DecisionAnswer::Objects(targets)) => {
            request.improvise = Some(object_ids(&targets));
        }
        (CastChoice::Convoke, DecisionAnswer::Objects(targets)) => {
            request.convoke = Some(object_ids(&targets));
        }
        (CastChoice::Replicate, DecisionAnswer::Number(times)) => request.replicate = Some(times),
        (CastChoice::Sacrifice, DecisionAnswer::Objects(targets)) => {
            request.sacrificed = Some(object_ids(&targets));
        }
        (CastChoice::Casualty, DecisionAnswer::Objects(targets)) => {
            request.casualty = object_ids(&targets).into_iter().next();
            request.casualty_considered = true;
        }
        (CastChoice::Splice, DecisionAnswer::Objects(targets)) => {
            request.spliced = Some(object_ids(&targets));
        }
        (CastChoice::SpliceTargets, DecisionAnswer::Objects(targets)) => {
            request.targets.get_or_insert_with(Vec::new).extend(targets);
        }
        _ => return Err(illegal(WRONG_CAST_ANSWER)),
    }
    advance_cast(state, player_id, request)
}

/// A step of the cast. It breaks when the cast now waits on
/// `GameState::pending_decision`.
type Step<T> = Result<ControlFlow<(), T>, ActionError>;

/// The choices of CR 601.2b.
struct Choices {
    way: CastWay,
    modes: Vec<u32>,
    optional_costs: Vec<u32>,
    /// CR 702.56a
    replicate: u32,
    /// CR 702.153a
    casualty: Option<ObjectId>,
}

/// CR 601.2: makes the choices of the cast in order (601.2b to 601.2d),
/// works out the total cost (601.2f), pays it (601.2h), and puts the spell
/// on the stack. An illegal cast leaves the game as it was (CR 732.1).
pub(crate) fn advance_cast(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
) -> Result<CastProgress, ActionError> {
    let mut before_mana_abilities = None;
    let progress = cast_steps(state, player_id, request, &mut before_mana_abilities);
    // CR 732.1: the mana abilities activated for an illegal cast are
    // reversed with it.
    if let (Err(_), Some(before)) = (&progress, before_mana_abilities) {
        *state = before;
    }
    progress
}

/// CR 702.81a: a card cast from the graveyard by its retrace has the
/// discard of a land card as an additional cost. A printed graveyard cost,
/// such as flashback, is another way to cast it and needs no discard.
fn add_retrace_cost(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
    definition: &mut CardDefinition,
) {
    if way == CastWay::Normal && retrace_applies(state, player_id, object_id) {
        definition
            .casting
            .additional_costs
            .push(AdditionalCost::retrace());
    }
}

/// The steps of `advance_cast`. Nothing changes before every choice is
/// made and checked. `before_mana_abilities` is set to the game as it was
/// when the steps activate mana abilities for the caster.
fn cast_steps(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    before_mana_abilities: &mut Option<GameState>,
) -> Result<CastProgress, ActionError> {
    let object_id = request.object_id;
    let mut definition = state
        .objects
        .get(&object_id)
        .map(|card| card.definition.clone())
        .unwrap_or_default();
    definition_as_requested(&request, &mut definition);
    let ControlFlow::Continue(choices) = make_choices(state, player_id, &mut request, &definition)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    add_retrace_cost(state, player_id, object_id, choices.way, &mut definition);
    let costs = ChosenCosts::new(&definition.casting, choices.way, &choices.optional_costs);
    let has_delve = delve_applies(&definition.casting, &costs);
    let ControlFlow::Continue(mut exiled) =
        choose_cost_objects(state, player_id, &request, &costs, &definition, has_delve)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let ControlFlow::Continue(sacrificed) = choose_sacrifice(state, player_id, &request, &costs)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let ControlFlow::Continue(discarded) = choose_discard(state, player_id, &request, &costs)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let mut base = base_cost(
        state,
        player_id,
        &definition,
        object_id,
        &costs,
        &choices.modes,
    )?;
    add_replicate_costs(&mut base, &definition.casting, choices.replicate);
    let ControlFlow::Continue(spliced) =
        choose_splice(state, player_id, &request, &definition, &base)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    add_splice_costs(state, &mut base, &spliced);

    // A cast that asked a decision pays from the mana pool, since the
    // payment sent with the action was made before the choice.
    let explicit = request.payment.clone().filter(|_| !request.asked);
    let ControlFlow::Continue(x) = announce_x(
        state,
        player_id,
        &request,
        &base,
        explicit.as_deref(),
        definition.casting.announces_x,
    )?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };

    let modes = &choices.modes;
    let spell = spell_effect_and_targets(
        state,
        player_id,
        &mut request,
        &definition,
        SpellShape {
            modes,
            x,
            way: choices.way,
            optional_cost_chosen: !choices.optional_costs.is_empty(),
            spliced: &spliced,
        },
    )?;
    let ControlFlow::Continue((effect, targets)) = spell else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let reduced_for_targets = reduce_for_targets(state, &definition, &mut base, &targets);
    let spell_x = state.pitched_x(costs.alternative.map(|cost| cost.kind), x, &exiled);
    let mana_value = spell_mana_value(&definition, modes, spell_x);
    // CR 113.6: the card types of the card where it is cast from.
    let spell_types = state
        .effective_card(object_id)
        .map_or_else(|| definition.card_types.clone(), |card| card.card_types);
    if let Some(reason) = state.spell_mana_value_prohibition(&spell_types, mana_value) {
        return Err(illegal(reason));
    }
    let has_x = definition
        .mana_cost
        .as_ref()
        .is_some_and(|cost| cost.symbols.contains(&ManaSymbol::X));
    if let Some(reason) = state
        .spell_with_x_prohibition(&spell_types)
        .filter(|_| has_x)
    {
        return Err(illegal(reason));
    }
    // CR 702.85a: cascade allows the cast only for a resulting spell with
    // a lower mana value.
    let free_cast_limit = state.free_cast_mana_value_below(player_id, object_id);
    if free_cast_limit.is_some_and(|limit| mana_value >= limit) {
        return Err(illegal(FREE_CAST_MANA_VALUE_TOO_HIGH));
    }

    let ControlFlow::Continue(improvised) =
        choose_improvise(state, player_id, &request, &definition, &base, x)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };

    let improvised_count = u32::try_from(improvised.len()).unwrap_or(u32::MAX);
    let reduction = reduction_for(&costs, &exiled);
    let improvised_off = GenericOff {
        reduction,
        paid: improvised_count,
        ..Default::default()
    };
    // CR 702.66b: delve applies once the total cost is determined.
    let delve_generic = has_delve.then(|| {
        let total = total_from_pool(state, player_id, &definition, &base, x, improvised_off);
        generic_mana(&total, x)
    });
    let ControlFlow::Continue(delved) = choose_delve(state, player_id, &request, delve_generic)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let delved_count = u32::try_from(delved.len()).unwrap_or(u32::MAX);
    let generic_off = GenericOff {
        reduction,
        paid: improvised_count.saturating_add(delved_count),
        ..Default::default()
    };
    // CR 702.51b: convoke applies once the total cost is determined.
    let convoke_total = definition.casting.convoke.then(|| {
        let mut total = total_from_pool(state, player_id, &definition, &base, x, generic_off);
        x_as_generic(&mut total, x);
        total
    });
    let ControlFlow::Continue(convoked) =
        choose_convoke(state, player_id, &request, convoke_total.as_ref(), x)?
    else {
        return Ok(CastProgress::AwaitsChoice);
    };
    let generic_off = GenericOff {
        paid: generic_off.paid.saturating_add(convoked.generic),
        colored: convoked.colored,
        ..generic_off
    };

    let purpose = state.spell_purpose(object_id);
    if request.in_resolution || request.asked {
        // CR 608.2g, 601.2g: the caster may activate mana abilities for
        // the total cost.
        let total = total_from_pool(state, player_id, &definition, &base, x, generic_off);
        *before_mana_abilities = tap_sources_for(state, player_id, &total, x, &purpose)?;
    }
    let payment = Payment {
        base: &base,
        x,
        // An empty payment, as a client sends for a bestowed cast, pays
        // from the pool.
        explicit: explicit.filter(|payments| !payments.is_empty()),
        reduced_for_targets,
        generic_off,
    };
    let (total, payments) = plan_payment(state, player_id, &definition, payment, &purpose)
        .map_err(|error| optional_costs_unpaid(error, &choices.optional_costs))?;
    let life = costs.life_to_pay(&total, &payments, x);
    if !state.can_pay_life(player_id, life) {
        return Err(illegal(NOT_ENOUGH_LIFE));
    }
    let casualty_power = choices
        .casualty
        .map(|creature| check_casualty(state, player_id, creature))
        .transpose()?;
    let sacrificed_mana_value = sacrificed
        .first()
        .map(|object_id| state.mana_value(*object_id));
    let mut sacrificed = sacrificed;
    sacrificed.extend(choices.casualty);
    exiled.extend(delved);
    let mut tapped = improvised;
    tapped.extend(convoked.creatures);
    let objects = CostObjects {
        exiled,
        tapped,
        sacrificed,
        discarded,
    };
    let exiled_cost_cards = objects.exiled.clone();
    let riders = pay_cost(state, player_id, &total, &payments, &purpose, life, objects)?;

    // CR 601.2a
    let from_hand = state.is_in_hand(player_id, object_id);
    // CR 702.34a: flashback from an effect casts the card for its mana
    // cost.
    let granted_flashback =
        choices.way == CastWay::Normal && state.has_granted_flashback(player_id, object_id);
    let mut entry = StackEntry::spell(object_id, player_id, targets, x);
    entry.mode_choices = choices.modes.clone();
    let record = CastRecord {
        caster: player_id.to_string(),
        way: choices.way,
        alternative: costs.alternative.map(|cost| cost.kind),
        optional_costs: choices.optional_costs,
        modes: choices.modes,
        x,
        colors_spent: colors_spent(&payments),
        colored_mana_spent: colored_mana_spent(&payments),
        effect,
        gains_haste: riders.gains_haste,
        cant_be_countered: riders.cant_be_countered,
        permanent_epoch: None,
        started_at: 0,
        mana_spent: mana_spent(&payments),
        replicate_count: choices.replicate,
        casualty_power,
        from_hand,
        exiled_cost_cards,
        granted_flashback,
        spliced,
        sacrificed_mana_value,
    };
    let cast = CastFacts {
        is_creature: spell_types.contains(&CardType::Creature),
        is_instant_or_sorcery: definition.card_types.contains(&CardType::Instant)
            || definition.card_types.contains(&CardType::Sorcery),
        has_storm: definition.keywords.contains_key(&Keyword::Storm),
        cascades: definition
            .keywords
            .get(&Keyword::Cascade)
            .copied()
            .unwrap_or_default(),
    };
    finish_cast(state, player_id, entry, record, cast);
    Ok(CastProgress::Cast)
}

/// CR 601.2b: the alternative cost, the modes, and the optional costs.
fn make_choices(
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

fn optional_costs_unpaid(error: ActionError, optional_costs: &[u32]) -> ActionError {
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
fn check_optional_costs(rules: &CastingRules, chosen: &[u32]) -> Result<Vec<u32>, ActionError> {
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
fn choose_cost_objects(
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
fn choose_exiled_cards(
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
fn no_cost_objects(request: &CastRequest) -> Step<Vec<ObjectId>> {
    match &request.cost_objects {
        Some(objects) if !objects.is_empty() => Err(illegal(INVALID_COST_OBJECTS)),
        _ => Ok(ControlFlow::Continue(vec![])),
    }
}

fn announce_x(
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

/// The choices of CR 601.2b that decide the effect of the spell.
struct SpellShape<'a> {
    modes: &'a [u32],
    x: u32,
    way: CastWay,
    /// CR 118.8b, 601.2c
    optional_cost_chosen: bool,
    /// CR 702.47a
    spliced: &'a [ObjectId],
}

/// CR 601.2c: the effect the spell is cast with and its targets.
fn spell_effect_and_targets(
    state: &mut GameState,
    player_id: &str,
    request: &mut CastRequest,
    definition: &CardDefinition,
    shape: SpellShape,
) -> Step<(Option<Effect>, Vec<SpellTarget>)> {
    let SpellShape {
        modes: chosen_modes,
        x,
        way,
        optional_cost_chosen,
        spliced,
    } = shape;
    let Some(modes) = &definition.casting.modes else {
        let effect = effect_as_cast(definition.spell_effect.as_ref(), None, &[], &[], x);
        // CR 702.47b: spliced effects add their targets after the targets of
        // the spell, so a shorter list would give their targets to the spell.
        let fewest = effect
            .as_ref()
            .filter(|_| spliced.is_empty())
            .and_then(|effect| {
                let slots = target_requirements_as_cast(effect, optional_cost_chosen).len();
                fewest_effect_targets(effect, slots)
            });
        let spell_targets = effect
            .as_ref()
            .map_or(0, |effect| target_requirements(effect).len());
        let effect = with_spliced_effects(state, effect, spliced);
        if !spliced.is_empty() {
            let asked =
                ask_spliced_targets(state, player_id, request, spell_targets, effect.as_ref(), x)?;
            if asked.is_break() {
                return Ok(ControlFlow::Break(()));
            }
        }
        let targets = request.targets.clone().unwrap_or_default();
        let targets = if let CastWay::Alternative(index) = way {
            let bestowed = definition
                .casting
                .alternative_costs
                .get(index)
                .is_some_and(|cost| cost.kind == crate::game::casting::AlternativeCostKind::Bestow);
            if bestowed {
                check_targets_from(
                    state,
                    player_id,
                    Some(request.object_id),
                    &crate::game::casting::bestow_target_requirements(),
                    &targets,
                )?;
                return Ok(ControlFlow::Continue((effect, targets)));
            }
            targets
        } else {
            targets
        };
        let spell = CastSpell {
            caster: player_id,
            object_id: request.object_id,
            optional_cost_chosen,
        };
        return checked_targets(state, spell, effect, fewest, targets);
    };
    let Some(per_mode) = mode_targets(state, player_id, request, modes, chosen_modes, x)? else {
        return Ok(ControlFlow::Break(()));
    };
    let counts: Vec<usize> = per_mode.iter().map(Vec::len).collect();
    let effect = effect_as_cast(None, Some(modes), chosen_modes, &counts, x);
    let effect = with_spliced_effects(state, effect, spliced);
    let spell = CastSpell {
        caster: player_id,
        object_id: request.object_id,
        optional_cost_chosen,
    };
    checked_targets(state, spell, effect, None, per_mode.concat())
}

/// CR 601.2c: the spell whose targets are checked.
#[derive(Clone, Copy)]
struct CastSpell<'a> {
    caster: &'a str,
    object_id: ObjectId,
    /// CR 118.8b, 601.2c
    optional_cost_chosen: bool,
}

fn checked_targets(
    state: &GameState,
    spell: CastSpell,
    effect: Option<Effect>,
    fewest: Option<usize>,
    targets: Vec<SpellTarget>,
) -> Step<(Option<Effect>, Vec<SpellTarget>)> {
    let requirements = effect
        .as_ref()
        .map(|effect| target_requirements_as_cast(effect, spell.optional_cost_chosen))
        .unwrap_or_default();
    check_target_count(
        state,
        spell.caster,
        Some(spell.object_id),
        &requirements,
        fewest,
        &targets,
    )?;
    Ok(ControlFlow::Continue((effect, targets)))
}

/// CR 601.2f: "This spell costs {N} less to cast if it targets ...".
/// Returns whether the cost was reduced.
fn reduce_for_targets(
    state: &GameState,
    definition: &CardDefinition,
    base: &mut ManaCost,
    targets: &[SpellTarget],
) -> bool {
    let Some(reduction) = &definition.casting.target_reduction else {
        return false;
    };
    let applies = targets.iter().any(|target| match target {
        SpellTarget::Object(object_id) => {
            object_matches_filters(state, *object_id, &reduction.filters)
        }
        SpellTarget::Player(_) => false,
    });
    if applies {
        reduce_generic(base, reduction.amount);
    }
    applies
}

/// CR 202.3: the mana value of the spell, with the X it was cast with
/// (CR 202.3e) and the cost of the halves that are cast (CR 709.3b).
fn spell_mana_value(definition: &CardDefinition, modes: &[u32], x: u32) -> u32 {
    let cost = definition
        .casting
        .mode_cost(modes)
        .or_else(|| definition.mana_cost.clone());
    cost.map_or(0, |cost| {
        let x_symbols = cost
            .symbols
            .iter()
            .filter(|symbol| **symbol == ManaSymbol::X)
            .count();
        let x_symbols = u32::try_from(x_symbols).unwrap_or(u32::MAX);
        cost.mana_value()
            .saturating_add(x.saturating_mul(x_symbols))
    })
}

/// What the card that was cast is, for the facts of the turn and the
/// abilities that trigger as it is cast.
struct CastFacts {
    is_creature: bool,
    is_instant_or_sorcery: bool,
    /// CR 702.40a
    has_storm: bool,
    /// CR 702.85c: each instance of cascade triggers separately.
    cascades: u32,
}

/// CR 601.2i: the spell becomes cast. CR 117.3c: the caster receives
/// priority, and a new round of passes starts.
fn finish_cast(
    state: &mut GameState,
    player_id: &str,
    entry: StackEntry,
    record: CastRecord,
    cast: CastFacts,
) {
    let object_id = entry.source_id();
    let targets = entry.targets.clone();
    let x = entry.x;
    let replicate_count = record.replicate_count;
    let casualty_power = record.casualty_power;
    state.push_to_stack(entry);
    // CR 601.2i: a permission to cast the card without paying its mana
    // cost is spent once the spell is cast. Without this, a card that
    // went back to exile would be cast over and over.
    state.revoke_free_cast(object_id);
    state.record_cast(object_id, record);
    // CR 702.40a: "copy it for each other spell that was cast before it
    // this turn", by any player.
    let spells_before = state.turn_trackers.spells_cast.values().sum::<u32>();
    state.record_spell_cast(player_id, cast.is_creature);
    let colors = state
        .effective_card(object_id)
        .map(|spell| spell.colors)
        .unwrap_or_default();
    state.turn_trackers.record_spell_colors(player_id, &colors);
    if cast.is_instant_or_sorcery {
        state
            .turn_trackers
            .record_instant_or_sorcery_cast(player_id);
    }
    state.emit_event(&GameEvent::SpellCast {
        object_id,
        controller: player_id.to_string(),
    });
    state.log_optional_costs_paid(object_id, player_id);
    state.announce_targets(object_id);
    if cast.has_storm {
        state.turn_trackers.record_storm_count(spells_before);
    }
    if cast.has_storm && spells_before > 0 {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: ExtendedEffect::CopySpell {
                spell: object_id,
                copies: spells_before,
                targets: targets.clone(),
                x,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: STORM_TRIGGER.into(),
        });
    }
    // CR 702.85a: the mana value is the spell's as it was cast.
    let cascade_mana_value = state.mana_value(object_id);
    for _ in 0..cast.cascades {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: LivingEndEffect::Cascade {
                mana_value: cascade_mana_value,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: CASCADE_TRIGGER.into(),
        });
    }
    // CR 702.56a: "When you cast this spell, if a replicate cost was paid
    // for it, copy it for each time its replicate cost was paid."
    if replicate_count > 0 {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: ExtendedEffect::CopySpell {
                spell: object_id,
                copies: replicate_count,
                targets: targets.clone(),
                x,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: REPLICATE_TRIGGER.into(),
        });
    }
    if let Some(power) = casualty_power {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: crate::game::effect::supplemental::SupplementalEffect::CasualtyCopy {
                spell: object_id,
                targets,
                x,
                power,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: CASUALTY_TRIGGER.into(),
        });
    }
    state.players_passed.clear();
}

/// CR 702.153a: the creature must be one the caster controls, and its
/// power is the X of the copy.
fn check_casualty(
    state: &GameState,
    player_id: &str,
    creature: ObjectId,
) -> Result<u32, ActionError> {
    let on_battlefield = state.battlefield.contains(&creature);
    let controlled = state
        .objects
        .get(&creature)
        .is_some_and(|card| card.controller() == player_id);
    let effective = state.effective_card(creature);
    let is_creature = effective.as_ref().is_some_and(|card| card.is_creature());
    if !on_battlefield || !controlled || !is_creature {
        return Err(illegal(INVALID_CASUALTY));
    }
    let power = effective.and_then(|card| card.power).unwrap_or(0);
    Ok(u32::try_from(power.max(0)).unwrap_or(u32::MAX))
}

fn object_ids(targets: &[SpellTarget]) -> Vec<ObjectId> {
    targets
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}
