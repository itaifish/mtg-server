use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{AdditionalCost, CastChoice, CastRequest, CastWay};
use crate::game::continuous::CastRecord;
use crate::game::keyword::Keyword;
#[cfg(any(test, feature = "test-support"))]
use crate::game::mana::SymbolPayment;
use crate::game::mana::{ManaCost, ManaSymbol, SpendPurpose};
#[cfg(any(test, feature = "test-support"))]
use crate::game::stack::SpellTarget;
use crate::game::stack::StackEntry;
use crate::game::state::{DecisionAnswer, GameState};

use super::legality::{illegal, life_payment_refusal, retrace_applies, validate_player};
use super::{check_state_and_triggers, ActionError};

mod announce;
mod ask;
mod checks;
mod convoke;
mod cost;
mod delve;
mod discard;
mod finish;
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

#[cfg(test)]
pub(super) use checks::check_fuse_zone;
pub(crate) use cost::{automatic_payment, NOT_ENOUGH_MANA};
#[cfg(test)]
pub(crate) use cost::{UNEQUAL_X, X_NOT_PAID};
#[cfg(test)]
pub(crate) use discard::INVALID_DISCARD;
pub(crate) use discard::{discard_candidates, land_discard_candidates};
pub use optional_cost::OptionalCostOffer;
pub(crate) use payment::cost_to_cast;
pub(crate) use sacrifice::sacrifice_candidates;
#[cfg(any(test, feature = "soak"))]
pub(crate) use splice::splice_candidates;
#[cfg(test)]
pub(crate) use splice::INVALID_SPLICE;

use announce::{
    announce_x, choose_cost_objects, choose_exiled_cards, make_choices, no_cost_objects,
    optional_costs_unpaid,
};
use convoke::choose_convoke;
use cost::{colored_mana_spent, colors_spent, generic_mana, mana_spent, x_as_generic};
use delve::{choose_delve, delve_applies};
use discard::choose_discard;
use finish::{
    check_casualty, finish_cast, object_ids, reduce_for_targets, spell_effect_and_targets,
    spell_mana_value, CastFacts, SpellShape,
};
use improvise::choose_improvise;
use payment::{
    add_replicate_costs, base_cost, pay_cost, plan_payment, total_from_pool, ChosenCosts,
    CostObjects, GenericOff, Payment,
};
use reduction_exile::reduction_for;
use resolution_mana::tap_sources_for;
use sacrifice::choose_sacrifice;
use spectacle::definition_as_requested;
use splice::{add_splice_costs, choose_splice};

pub const WAY_NOT_AVAILABLE: &str = "the card can't be cast that way now";
pub(crate) const INVALID_MODES: &str = "the chosen modes are not a legal choice for this spell";
pub(crate) const INVALID_OPTIONAL_COST: &str = "the card has no such optional cost";
pub(crate) const REPEATED_OPTIONAL_COST: &str = "an optional cost can be chosen only once";
pub const OPTIONAL_COSTS_UNPAID: &str =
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
#[cfg(any(test, feature = "test-support"))]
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
    request: CastRequest,
    choice: CastChoice,
    answer: DecisionAnswer,
) -> Result<CastProgress, ActionError> {
    let request = answered_request(request, choice, answer)?;
    advance_cast(state, player_id, request)
}

/// The request with the answer to one of its cast choices filled in. The
/// cast goes on from that request.
pub fn answered_request(
    mut request: CastRequest,
    choice: CastChoice,
    answer: DecisionAnswer,
) -> Result<CastRequest, ActionError> {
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
    Ok(request)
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

/// The mana a cast must pay once every choice is made, before any mana
/// ability is activated for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastCost {
    /// CR 601.2f: the total cost the mana pool pays, with each Phyrexian
    /// symbol still a mana symbol.
    pub total: ManaCost,
    pub x: u32,
    /// CR 106.6: what the mana is spent on, which decides the restricted
    /// mana that can pay.
    pub purpose: SpendPurpose,
}

/// How far a cast with the choices in a request gets before its payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CastPreview {
    /// The cast waits on `GameState::pending_decision` for the next choice.
    AwaitsChoice,
    /// Every choice is made and checked, and the pool must pay the cost.
    Ready(CastCost),
}

/// Runs the cast in `request` up to its payment. The game is left in the
/// middle of the cast, with a decision open or with the choices made, so a
/// caller previews on a copy of the game.
pub fn preview_cast(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
) -> Result<CastPreview, ActionError> {
    validate_player(state, player_id)?;
    let mut cost = None;
    let mut before_mana_abilities = None;
    cast_steps(
        state,
        player_id,
        request,
        &mut before_mana_abilities,
        Some(&mut cost),
    )?;
    Ok(cost.map_or(CastPreview::AwaitsChoice, CastPreview::Ready))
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
    let progress = cast_steps(state, player_id, request, &mut before_mana_abilities, None);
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
/// when the steps activate mana abilities for the caster. With `preview`,
/// the steps stop before the payment and put the cost there.
fn cast_steps(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    before_mana_abilities: &mut Option<GameState>,
    preview: Option<&mut Option<CastCost>>,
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
    if let Some(preview) = preview {
        *preview = Some(CastCost {
            total: total_from_pool(state, player_id, &definition, &base, x, generic_off),
            x,
            purpose,
        });
        return Ok(CastProgress::AwaitsChoice);
    }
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
        return Err(illegal(life_payment_refusal(state, player_id)));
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
