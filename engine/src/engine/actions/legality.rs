use crate::game::ability::ActivatedAbility;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{
    AlternativeCost, AlternativeCostKind, CastTiming, CastWay, CastZone, CastingRules,
    CostComponent,
};
use crate::game::mana::{Color, ManaSymbol};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, CombatState, GameState};
use crate::game::zone::ZoneType;

use super::ability_cost::can_pay_costs;
use super::cast::{discard_candidates, land_discard_candidates, sacrifice_candidates};
use super::combat::{
    ATTACKERS_ALREADY_DECLARED, BLOCKERS_ALREADY_DECLARED, NOT_ACTIVE_PLAYER,
    NOT_DECLARE_ATTACKERS_STEP, NOT_DECLARE_BLOCKERS_STEP, NOT_DEFENDING_PLAYER, NO_COMBAT,
    NO_PRIORITY,
};
use super::selector::condition_holds_from;
use super::ActionError;

mod bestow;
mod modes;
mod relations;
mod target_count;
mod targets;
#[cfg(test)]
mod tests_priority_windows;
mod x_cost;

pub(crate) use bestow::{bestow_target_kinds, bestow_targets, is_bestow};
pub(crate) use modes::{check_enough_modes, choosable_modes, TOO_FEW_MODES};
pub use relations::RelatedTargets;
#[cfg(any(test, feature = "soak"))]
pub(crate) use relations::TargetChoices;
pub(crate) use relations::{next_repeatable_target_choices, next_target_choices, target_choices};
#[cfg(test)]
pub(crate) use target_count::VARIABLE_TARGET_COUNT;
pub(crate) use target_count::{check_target_count, fewest_ability_targets, fewest_effect_targets};
#[cfg(test)]
pub(crate) use targets::is_legal_target;
pub(crate) use targets::{
    check_targets_from, is_legal_target_from, legal_targets, legal_targets_from,
};
#[cfg(test)]
pub(crate) use x_cost::NO_X;
pub(crate) use x_cost::{XCost, ANY_X};

pub(crate) const CHOICE_PENDING: &str = "a choice must be answered first";
pub(crate) const NOT_SORCERY_SPEED: &str =
    "this is possible only in your main phase while the stack is empty";
pub(crate) const LAND_ALREADY_PLAYED: &str = "already played a land this turn";
pub(crate) const NOT_IN_HAND: &str = "card is not in your hand";
pub(crate) const NOT_A_LAND: &str = "card is not a land";
pub(crate) const OBJECT_NOT_FOUND: &str = "object not found";
pub(crate) const NO_MANA_COST: &str = "card has no mana cost";
pub(crate) const ADDITIONAL_COST_UNPAYABLE: &str = "an additional cost of the spell cannot be paid";
pub(crate) const NOT_ON_BATTLEFIELD: &str = "object is not on the battlefield";
pub(crate) const NOT_YOUR_PERMANENT: &str = "you don't control this permanent";
pub(crate) const INVALID_ABILITY_INDEX: &str = "invalid ability index";
pub(crate) const NOT_A_MANA_ABILITY: &str = "not a mana ability";
pub(crate) const ALREADY_TAPPED: &str = "permanent is already tapped";
pub(crate) const SUMMONING_SICK: &str = "creature has summoning sickness";
pub(crate) const NOT_ENOUGH_LIFE: &str = "not enough life to pay";
pub(crate) const LIFE_CANNOT_CHANGE: &str = "your life total can't change, so you can't pay life";
pub(crate) const ILLEGAL_TARGET: &str = "illegal target";
pub(crate) const WRONG_CAST_TIME: &str = "this spell can't be cast at this time";
pub(crate) const ACTIVATION_CONDITION_UNMET: &str =
    "the condition for activating this ability is not met";
pub(crate) const CANT_CAST_NONCREATURE_FROM_ZONE: &str =
    "noncreature spells can't be cast from this zone";
pub(crate) const BEFORE_FIRST_TURN: &str = "no player gets priority before the first turn";
pub(crate) const DECLARATIONS_FIRST: &str =
    "spells and abilities wait until attackers or blockers are declared";

pub fn illegal(message: &str) -> ActionError {
    ActionError::Illegal(message.into())
}

/// CR 119.4, 119.8: why a player who cannot pay an amount of life above 0 is refused.
pub(crate) fn life_payment_refusal(state: &GameState, player_id: &str) -> &'static str {
    if state.life_total_cant_change(player_id) {
        LIFE_CANNOT_CHANGE
    } else {
        NOT_ENOUGH_LIFE
    }
}

pub(crate) fn validate_player(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    if !state.has_player(player_id) {
        return Err(ActionError::PlayerNotFound(player_id.to_string()));
    }
    Ok(())
}

/// While the game waits on a choice, the only actions are the answer and a
/// concession.
pub(crate) fn check_no_pending_choice(state: &GameState) -> Result<(), ActionError> {
    if state.pending_decision.is_some() {
        return Err(illegal(CHOICE_PENDING));
    }
    Ok(())
}

/// CR 117.1: the player holds priority and may pass it.
pub(crate) fn check_priority(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    check_no_pending_choice(state)?;
    if !state.has_priority(player_id) {
        return Err(illegal(NO_PRIORITY));
    }
    Ok(())
}

/// CR 117.1: the player holds priority and may cast a spell, activate an
/// ability or play a land.
pub(crate) fn check_priority_action(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    check_priority(state, player_id)?;
    // CR 103.8, 502.4: no player gets priority before the first turn.
    if state.is_before_first_turn() {
        return Err(illegal(BEFORE_FIRST_TURN));
    }
    if declarations_pending(state) {
        return Err(illegal(DECLARATIONS_FIRST));
    }
    Ok(())
}

/// CR 508.1, 509.1, 117.3a: attackers and blockers are declared as the first
/// action of their steps, before any player gets priority.
pub(crate) fn declarations_pending(state: &GameState) -> bool {
    match state.phase {
        Phase::Combat(CombatStep::DeclareAttackers) => state.combat.is_none(),
        Phase::Combat(CombatStep::DeclareBlockers) => state
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.attackers.is_empty() && !combat.blockers_declared),
        _ => false,
    }
}

/// CR 307.1: a player who has priority, in a main phase of their turn, while
/// the stack is empty.
pub(crate) fn check_sorcery_speed(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    check_priority_action(state, player_id)?;
    let is_main_phase = matches!(state.phase, Phase::PrecombatMain | Phase::PostcombatMain);
    let is_their_turn = state.active_player().id == player_id;
    if !is_main_phase || !is_their_turn || !state.stack.is_empty() {
        return Err(illegal(NOT_SORCERY_SPEED));
    }
    Ok(())
}

/// CR 117.1a: an instant can be cast any time its controller has priority.
/// Every other spell is cast at sorcery speed.
/// CR 702.8a: a card with flash can be cast any time an instant could.
fn check_spell_timing(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    let card_types = state
        .effective_card(object_id)
        .map(|card| card.card_types.clone())
        .unwrap_or_default();
    let is_instant = card_types.contains(&CardType::Instant);
    // CR 702.8a: an effect can give sorcery spells the timing of flash.
    let sorcery_as_flash =
        card_types.contains(&CardType::Sorcery) && state.may_cast_sorceries_as_flash(player_id);
    let instant_speed = is_instant || state.has_flash(object_id) || sorcery_as_flash;
    // CR 702.170d: a plotted card is cast as a sorcery.
    let plotted = state.is_plotted(object_id);
    // CR 101.2, 307.5: "only any time they could cast a sorcery" wins over
    // a permission to cast at another time.
    if instant_speed && !plotted && !state.casts_only_as_sorcery(player_id) {
        check_priority_action(state, player_id)
    } else {
        check_sorcery_speed(state, player_id)
    }
}

/// "Cast this spell only ...": the time the card itself allows.
fn check_cast_timing(
    state: &GameState,
    player_id: &str,
    timing: Option<CastTiming>,
) -> Result<(), ActionError> {
    let is_their_turn = state.active_player().id == player_id;
    let allowed = match timing {
        None => true,
        Some(CastTiming::YourTurn) => is_their_turn,
        Some(CastTiming::OpponentsTurn) => !is_their_turn,
        Some(CastTiming::Combat) => matches!(state.phase, Phase::Combat(_)),
    };
    if !allowed {
        return Err(illegal(WRONG_CAST_TIME));
    }
    Ok(())
}

/// The zone the player can cast the card from, if any.
/// - CR 601.3: a player casts cards from their hand.
/// - CR 702.138a: escape casts the card from its owner's graveyard.
/// - CR 601.3b: an effect can let a player cast a card from exile or from
///   a graveyard.
fn cast_zone(state: &GameState, player_id: &str, object_id: ObjectId) -> Option<ZoneType> {
    if state.is_in_hand(player_id, object_id) {
        return Some(ZoneType::Hand);
    }
    let in_their_graveyard = state
        .player_zones
        .get(player_id)
        .is_some_and(|zones| zones.graveyard.contains(&object_id));
    if in_their_graveyard {
        return Some(ZoneType::Graveyard);
    }
    state
        .may_cast_from_exile(player_id, object_id)
        .then_some(ZoneType::Exile)
}

/// CR 702.81a: the card is cast from the graveyard by its retrace, which
/// needs a land card in the hand to discard. Another permission to cast it
/// from the graveyard needs no discard.
pub(crate) fn retrace_applies(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    state.has_retrace(player_id, object_id)
        && !state.may_cast_from_graveyard(player_id, object_id)
        && !land_discard_candidates(state, player_id, object_id).is_empty()
}

/// Whether the parts of an alternative cost that are not mana can be paid.
fn can_pay_components(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    cost: &AlternativeCost,
) -> bool {
    can_pay_all(state, player_id, object_id, &cost.components)
}

/// CR 601.2b, 601.2h: the additional costs the caster must pay can be
/// paid, such as "As an additional cost to cast this spell, sacrifice a
/// creature." The optional ones are not checked.
fn can_pay_mandatory_additional_costs(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    rules: &CastingRules,
) -> bool {
    let components: Vec<CostComponent> = rules
        .additional_costs
        .iter()
        .filter(|cost| !cost.optional)
        .flat_map(|cost| cost.components.iter().cloned())
        .collect();
    can_pay_all(state, player_id, object_id, &components)
}

fn can_pay_all(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    components: &[CostComponent],
) -> bool {
    components.iter().all(|component| match component {
        CostComponent::PayLife(amount) => state.can_pay_life(player_id, *amount),
        CostComponent::PayLifeX => true,
        CostComponent::ExileOtherCardsFromGraveyard(_)
        | CostComponent::ExileOtherCardsWithCardTypes(_)
        | CostComponent::CollectEvidence(_) => {
            let others: Vec<ObjectId> = state
                .player_zones
                .get(player_id)
                .map(|zones| {
                    zones
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|card| *card != object_id)
                        .collect()
                })
                .unwrap_or_default();
            component.exile_requirement().is_some_and(|requirement| {
                state.exile_requirement_met_by_some(&others, requirement)
            })
        }
        CostComponent::Sacrifice { count, filters } => {
            sacrifice_candidates(state, player_id, filters).len() >= *count as usize
        }
        CostComponent::ExileFromHand { colors } => {
            let exiled = components
                .iter()
                .filter(|component| matches!(component, CostComponent::ExileFromHand { .. }))
                .count();
            hand_exile_candidates(state, player_id, object_id, colors).len() >= exiled
        }
        CostComponent::Discard(count) => {
            discard_candidates(state, player_id, object_id).len() >= *count as usize
        }
        CostComponent::DiscardLand(count) => {
            land_discard_candidates(state, player_id, object_id).len() >= *count as usize
        }
        // Exiling no card pays the cost.
        CostComponent::ExileAnyNumberFromHand { .. } => true,
    })
}

/// The other cards in the player's hand that have one of `colors`.
pub(crate) fn hand_exile_candidates(
    state: &GameState,
    player_id: &str,
    spell: ObjectId,
    colors: &[Color],
) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .filter(|card| *card != spell)
                .filter(|card| {
                    state.objects.get(card).is_some_and(|card| {
                        colors
                            .iter()
                            .any(|color| card.definition.colors.contains(color))
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// CR 601.2: the ways the player can start to cast the card now. The
/// targets and the payment are checked as the spell is cast. A bestow cost
/// is a way only while the bestowed spell has a creature to target.
/// - CR 305.9: a land has no mana cost and cannot be cast.
/// - CR 118.9: an alternative cost is paid in place of the mana cost.
/// - CR 101.2: an effect that says a player can't cast spells wins.
pub(crate) fn castable_ways(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<Vec<CastWay>, ActionError> {
    check_priority_action(state, player_id)?;
    castable_ways_with_timing(state, player_id, object_id, true)
}

/// CR 608.2g: the ways to cast a card while a spell or ability resolves.
/// The caster needs no priority, and the card type sets no timing.
/// CR 307.5: a player who can cast spells only when they could cast a
/// sorcery can't cast one now.
pub(crate) fn castable_ways_in_resolution(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<Vec<CastWay>, ActionError> {
    if state.casts_only_as_sorcery(player_id) {
        return Err(illegal(NOT_SORCERY_SPEED));
    }
    castable_ways_with_timing(state, player_id, object_id, false)
}

fn castable_ways_with_timing(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    check_type_timing: bool,
) -> Result<Vec<CastWay>, ActionError> {
    let zone = cast_zone(state, player_id, object_id).ok_or_else(|| illegal(NOT_IN_HAND))?;
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;

    let mut ways = vec![];
    let free_from_exile = state.may_cast_free_from_exile(player_id, object_id);
    let allowed_from_zone = zone != ZoneType::Graveyard
        || state.may_cast_from_graveyard(player_id, object_id)
        || retrace_applies(state, player_id, object_id);
    if (allowed_from_zone && card.definition.mana_cost.is_some()) || free_from_exile {
        ways.push(CastWay::Normal);
    }
    // CR 118.9a: a card cast without paying its mana cost has no other
    // alternative cost to pay.
    let zone_allows = |cost: &AlternativeCost| match cost.cast_from {
        CastZone::Only(only) => only == zone,
        CastZone::Any => allowed_from_zone && !free_from_exile,
    };
    let alternatives = &card.definition.casting.alternative_costs;
    ways.extend(
        alternatives
            .iter()
            .enumerate()
            .filter(|(_, cost)| {
                let is_your_turn = state.active_player().id == player_id;
                let timing_allows =
                    (cost.kind != AlternativeCostKind::Pitch || cost.any_turn || !is_your_turn)
                        && (!cost.your_turn_only || is_your_turn);
                // CR 601.2c: a bestowed spell needs a creature to target.
                let has_targets = cost.kind != AlternativeCostKind::Bestow
                    || !bestow_targets(state, player_id, object_id).is_empty();
                // CR 702.137a
                let spectacle_allows = cost.kind != AlternativeCostKind::Spectacle
                    || state.opponents_who_lost_life_this_turn(player_id) > 0;
                timing_allows
                    && has_targets
                    && spectacle_allows
                    && zone_allows(cost)
                    && can_pay_components(state, player_id, object_id, cost)
            })
            .map(|(index, _)| CastWay::Alternative(index)),
    );
    if ways.is_empty() {
        let reason = if zone == ZoneType::Hand {
            NO_MANA_COST
        } else {
            NOT_IN_HAND
        };
        return Err(illegal(reason));
    }
    if !can_pay_mandatory_additional_costs(state, player_id, object_id, &card.definition.casting) {
        return Err(illegal(ADDITIONAL_COST_UNPAYABLE));
    }

    if check_type_timing {
        check_spell_timing(state, player_id, object_id)?;
    }
    check_cast_timing(state, player_id, card.definition.casting.timing)?;
    if let Some(reason) = state.cast_prohibition(player_id, zone) {
        return Err(illegal(reason));
    }
    let spell_types = state.effective_card(object_id).map_or_else(
        || card.definition.card_types.clone(),
        |spell| spell.card_types,
    );
    if state.noncreature_cast_prohibited(&spell_types, zone) {
        return Err(illegal(CANT_CAST_NONCREATURE_FROM_ZONE));
    }
    // CR 601.2e: a spell whose mana value is known before X and the modes
    // are chosen can't start to be cast when an effect forbids that value.
    let forbidden = fixed_mana_value(&card.definition)
        .and_then(|mana_value| state.spell_mana_value_prohibition(&spell_types, mana_value));
    if let Some(reason) = forbidden {
        return Err(illegal(reason));
    }
    let has_x = card
        .definition
        .mana_cost
        .as_ref()
        .is_some_and(|cost| cost.symbols.contains(&ManaSymbol::X));
    if let Some(reason) = state
        .spell_with_x_prohibition(&spell_types)
        .filter(|_| has_x)
    {
        return Err(illegal(reason));
    }
    if let Some(modes) = &card.definition.casting.modes {
        check_enough_modes(state, player_id, modes)?;
    }
    Ok(ways)
}

/// CR 202.3: the mana value of the card as a spell, when it does not
/// depend on X (CR 202.3e) or on the halves that are cast (CR 709.3b).
fn fixed_mana_value(definition: &CardDefinition) -> Option<u32> {
    let cost = definition.mana_cost.as_ref()?;
    let varies = cost.symbols.contains(&ManaSymbol::X) || !definition.casting.mode_costs.is_empty();
    (!varies).then(|| cost.mana_value())
}

/// CR 305.1, 305.2, 305.2a
pub(crate) fn check_land_play(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    check_sorcery_speed(state, player_id)?;
    let has_played_a_land = state.lands_played_this_turn > 0;
    if has_played_a_land && state.lands_played_this_turn >= state.land_plays_allowed(player_id) {
        return Err(illegal(LAND_ALREADY_PLAYED));
    }
    if !state.is_in_hand(player_id, object_id)
        && !state.may_play_from_exile(player_id, object_id)
        && !may_play_from_graveyard(state, player_id, object_id)
    {
        return Err(illegal(NOT_IN_HAND));
    }
    let is_land = state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Land))
        || state
            .objects
            .get(&object_id)
            .is_some_and(|card| card.has_modal_land_back());
    if !is_land {
        return Err(illegal(NOT_A_LAND));
    }
    Ok(())
}

/// CR 305.1: a land card in the player's graveyard that an effect lets them
/// play, unless a rule keeps it from entering the battlefield from there.
fn may_play_from_graveyard(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    let is_land_card = state.objects.get(&object_id).is_some_and(|card| {
        card.definition.card_types.contains(&CardType::Land) || card.has_modal_land_back()
    });
    is_land_card
        && state
            .player_zones
            .get(player_id)
            .is_some_and(|zones| zones.graveyard.contains(&object_id))
        && state.may_play_lands_from_graveyard(player_id)
        && !state.entry_from_zone_prohibited(object_id, ZoneType::Graveyard)
}

/// CR 605.3a: whether the player can activate this mana ability now. Returns
/// the ability.
pub(crate) fn check_mana_ability(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<ActivatedAbility, ActionError> {
    check_priority_action(state, player_id)?;
    if !state.battlefield.contains(&object_id) {
        return Err(illegal(NOT_ON_BATTLEFIELD));
    }
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    if card.controller() != player_id {
        return Err(illegal(NOT_YOUR_PERMANENT));
    }
    // CR 613: a land that is a Mountain under Blood Moon has the mana
    // ability of a Mountain and none of its printed abilities.
    let ability = state
        .effective_card(object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?
        .activated_abilities(ZoneType::Battlefield)
        .into_iter()
        .nth(ability_index)
        .ok_or_else(|| illegal(INVALID_ABILITY_INDEX))?;
    if !ability.is_mana_ability {
        return Err(illegal(NOT_A_MANA_ABILITY));
    }
    if let Some(reason) = state.activated_ability_prohibited(player_id, object_id, true) {
        return Err(illegal(reason));
    }
    check_activation_condition(state, player_id, object_id, &ability)?;
    can_pay_costs(state, player_id, object_id, &ability.costs)?;
    Ok(ability)
}

/// CR 602.5: "Activate only if" is checked as the ability is activated.
pub(crate) fn check_activation_condition(
    state: &GameState,
    player_id: &str,
    source_id: ObjectId,
    ability: &ActivatedAbility,
) -> Result<(), ActionError> {
    let Some(condition) = &ability.condition else {
        return Ok(());
    };
    if condition_holds_from(state, condition, player_id, source_id)? {
        Ok(())
    } else {
        Err(illegal(ACTIVATION_CONDITION_UNMET))
    }
}

/// CR 508.1: whether the player can declare attackers now.
pub(crate) fn check_declare_attackers(
    state: &GameState,
    player_id: &str,
) -> Result<(), ActionError> {
    if !matches!(state.phase, Phase::Combat(CombatStep::DeclareAttackers)) {
        return Err(illegal(NOT_DECLARE_ATTACKERS_STEP));
    }
    check_priority(state, player_id)?;
    if state.active_player().id != player_id {
        return Err(illegal(NOT_ACTIVE_PLAYER));
    }
    if state.combat.is_some() {
        return Err(illegal(ATTACKERS_ALREADY_DECLARED));
    }
    Ok(())
}

/// CR 509.1: whether the player can declare blockers now. Declaring blockers
/// is a turn-based action, so the defending player does not need priority.
pub(crate) fn check_declare_blockers(
    state: &GameState,
    player_id: &str,
) -> Result<(), ActionError> {
    check_no_pending_choice(state)?;
    if !matches!(state.phase, Phase::Combat(CombatStep::DeclareBlockers)) {
        return Err(illegal(NOT_DECLARE_BLOCKERS_STEP));
    }
    let combat = state.combat.as_ref().ok_or_else(|| illegal(NO_COMBAT))?;
    if !is_defending(state, combat, player_id) {
        return Err(illegal(NOT_DEFENDING_PLAYER));
    }
    if combat.blockers_declared_by.contains(player_id) {
        return Err(illegal(BLOCKERS_ALREADY_DECLARED));
    }
    Ok(())
}

/// CR 506.2: a player is defending when a creature attacks them, a
/// planeswalker they control, or a battle they protect.
pub(crate) fn is_defending(state: &GameState, combat: &CombatState, player_id: &str) -> bool {
    combat
        .attackers
        .iter()
        .any(|attacker| match &attacker.target {
            AttackTarget::Player(id) => id == player_id,
            AttackTarget::Planeswalker(object_id) => state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id),
            AttackTarget::Battle(object_id) => state
                .objects
                .get(object_id)
                .is_some_and(|card| card.protector.as_deref() == Some(player_id)),
        })
}
