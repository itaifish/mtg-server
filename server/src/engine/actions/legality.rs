use crate::game::ability::{AbilityCost, ActivatedAbility};
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::{AlternativeCost, CastTiming, CastWay, CostComponent};
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::{ControllerFilter, TargetKind};
use crate::game::event::object_matches_filters;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{AttackTarget, CombatState, GameState};
use crate::game::zone::ZoneType;

use super::combat::{
    ATTACKERS_ALREADY_DECLARED, BLOCKERS_ALREADY_DECLARED, NOT_ACTIVE_PLAYER,
    NOT_DECLARE_ATTACKERS_STEP, NOT_DECLARE_BLOCKERS_STEP, NOT_DEFENDING_PLAYER, NO_COMBAT,
    NO_PRIORITY,
};
use super::ActionError;

pub(crate) const CHOICE_PENDING: &str = "a choice must be answered first";
pub(crate) const NOT_SORCERY_SPEED: &str =
    "this is possible only in your main phase while the stack is empty";
pub(crate) const LAND_ALREADY_PLAYED: &str = "already played a land this turn";
pub(crate) const NOT_IN_HAND: &str = "card is not in your hand";
pub(crate) const NOT_A_LAND: &str = "card is not a land";
pub(crate) const OBJECT_NOT_FOUND: &str = "object not found";
pub(crate) const NO_MANA_COST: &str = "card has no mana cost";
pub(crate) const NOT_ON_BATTLEFIELD: &str = "object is not on the battlefield";
pub(crate) const NOT_YOUR_PERMANENT: &str = "you don't control this permanent";
pub(crate) const INVALID_ABILITY_INDEX: &str = "invalid ability index";
pub(crate) const NOT_A_MANA_ABILITY: &str = "not a mana ability";
pub(crate) const ALREADY_TAPPED: &str = "permanent is already tapped";
pub(crate) const SUMMONING_SICK: &str = "creature has summoning sickness";
pub(crate) const NOT_ENOUGH_LIFE: &str = "not enough life to pay";
pub(crate) const ILLEGAL_TARGET: &str = "illegal target";
pub(crate) const WRONG_CAST_TIME: &str = "this spell can't be cast at this time";

/// CR 305.2
const LANDS_PER_TURN: u32 = 1;

/// The card type that a permanent needs to be a target of each kind.
const PERMANENT_TARGET_TYPES: [(TargetKind, CardType); 5] = [
    (TargetKind::Creature, CardType::Creature),
    (TargetKind::Planeswalker, CardType::Planeswalker),
    (TargetKind::Artifact, CardType::Artifact),
    (TargetKind::Enchantment, CardType::Enchantment),
    (TargetKind::Land, CardType::Land),
];

pub(crate) fn illegal(message: &str) -> ActionError {
    ActionError::Illegal(message.into())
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

/// CR 117.1
pub(crate) fn check_priority(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    check_no_pending_choice(state)?;
    if !state.has_priority(player_id) {
        return Err(illegal(NO_PRIORITY));
    }
    Ok(())
}

/// CR 307.1: a player who has priority, in a main phase of their turn, while
/// the stack is empty.
pub(crate) fn check_sorcery_speed(state: &GameState, player_id: &str) -> Result<(), ActionError> {
    check_priority(state, player_id)?;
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
    let is_instant = state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Instant));
    if is_instant || state.has_flash(object_id) {
        check_priority(state, player_id)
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
/// - CR 601.3b: an effect can let a player cast a card from exile.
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

/// Whether the parts of an alternative cost that are not mana can be paid.
fn can_pay_components(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    cost: &AlternativeCost,
) -> bool {
    cost.components.iter().all(|component| match component {
        CostComponent::PayLife(amount) => state.can_pay_life(player_id, *amount),
        CostComponent::ExileOtherCardsFromGraveyard(count) => {
            let others = state.player_zones.get(player_id).map_or(0, |zones| {
                zones
                    .graveyard
                    .iter()
                    .filter(|card| **card != object_id)
                    .count()
            });
            others >= *count as usize
        }
    })
}

/// CR 601.2: the ways the player can start to cast the card now. The
/// targets and the payment are checked as the spell is cast.
/// - CR 305.9: a land has no mana cost and cannot be cast.
/// - CR 118.9: an alternative cost is paid in place of the mana cost.
/// - CR 101.2: an effect that says a player can't cast spells wins.
pub(crate) fn castable_ways(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<Vec<CastWay>, ActionError> {
    check_priority(state, player_id)?;
    let zone = cast_zone(state, player_id, object_id).ok_or_else(|| illegal(NOT_IN_HAND))?;
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;

    let mut ways = vec![];
    if zone != ZoneType::Graveyard && card.definition.mana_cost.is_some() {
        ways.push(CastWay::Normal);
    }
    let alternatives = &card.definition.casting.alternative_costs;
    ways.extend(
        alternatives
            .iter()
            .enumerate()
            .filter(|(_, cost)| {
                cost.from_zone == zone && can_pay_components(state, player_id, object_id, cost)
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

    check_spell_timing(state, player_id, object_id)?;
    check_cast_timing(state, player_id, card.definition.casting.timing)?;
    if let Some(reason) = state.cast_prohibition(player_id, zone) {
        return Err(illegal(reason));
    }
    Ok(ways)
}

/// CR 305.1, 305.2
/// TODO: effects that raise the land limit (Exploration) or let a player
/// play a land from another zone (Crucible of Worlds)
pub(crate) fn check_land_play(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    check_sorcery_speed(state, player_id)?;
    if state.lands_played_this_turn >= LANDS_PER_TURN {
        return Err(illegal(LAND_ALREADY_PLAYED));
    }
    if !state.is_in_hand(player_id, object_id) {
        return Err(illegal(NOT_IN_HAND));
    }
    let is_land = state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Land));
    if !is_land {
        return Err(illegal(NOT_A_LAND));
    }
    Ok(())
}

/// CR 605.3a: whether the player can activate this mana ability now. Returns
/// the ability.
pub(crate) fn check_mana_ability(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    ability_index: usize,
) -> Result<ActivatedAbility, ActionError> {
    check_priority(state, player_id)?;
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
    check_costs(state, player_id, object_id, &ability.costs)?;
    Ok(ability)
}

/// Whether `player_id` can pay every cost of an ability or effect of the
/// object `object_id`.
pub(crate) fn check_costs(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
) -> Result<(), ActionError> {
    costs
        .iter()
        .try_for_each(|cost| check_cost(state, player_id, object_id, cost))
}

fn check_cost(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    cost: &AbilityCost,
) -> Result<(), ActionError> {
    match cost {
        AbilityCost::TapSelf => {
            let card = state
                .objects
                .get(&object_id)
                .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
            if card.tapped {
                return Err(illegal(ALREADY_TAPPED));
            }
            // CR 302.6, 702.10b
            let is_sick_creature = card.summoning_sick
                && state.effective_card(object_id).is_some_and(|effective| {
                    effective.is_creature() && !effective.has_keyword(&Keyword::Haste)
                });
            if is_sick_creature {
                return Err(illegal(SUMMONING_SICK));
            }
            Ok(())
        }
        // CR 701.21a: a player sacrifices a permanent they control.
        AbilityCost::SacrificeSelf => {
            if !state.battlefield.contains(&object_id) {
                return Err(illegal(NOT_ON_BATTLEFIELD));
            }
            Ok(())
        }
        // CR 701.43b: a permanent can be exerted even if it is tapped.
        AbilityCost::ExertSelf => Ok(()),
        // CR 119.4
        AbilityCost::PayLife(amount) => {
            if !state.can_pay_life(player_id, *amount) {
                return Err(illegal(NOT_ENOUGH_LIFE));
            }
            Ok(())
        }
        unsupported => Err(unimplemented_cost(unsupported)),
    }
}

/// Pays every cost. Nothing is paid if a cost cannot be paid.
pub(crate) fn pay_costs(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
) -> Result<(), ActionError> {
    check_costs(state, player_id, object_id, costs)?;
    costs
        .iter()
        .try_for_each(|cost| pay_cost(state, player_id, object_id, cost))
}

fn pay_cost(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    cost: &AbilityCost,
) -> Result<(), ActionError> {
    match cost {
        AbilityCost::TapSelf => {
            let card = state
                .objects
                .get_mut(&object_id)
                .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
            card.tapped = true;
            Ok(())
        }
        AbilityCost::PayLife(amount) => {
            if !state.pay_life(player_id, *amount) {
                return Err(illegal(NOT_ENOUGH_LIFE));
            }
            Ok(())
        }
        AbilityCost::SacrificeSelf => {
            state.send_to_graveyard(object_id);
            Ok(())
        }
        AbilityCost::ExertSelf => {
            state.exert(object_id);
            Ok(())
        }
        unsupported => Err(unimplemented_cost(unsupported)),
    }
}

fn unimplemented_cost(cost: &AbilityCost) -> ActionError {
    ActionError::Unimplemented(format!("the cost {cost:?}"))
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
    if !is_defending(combat, player_id) {
        return Err(illegal(NOT_DEFENDING_PLAYER));
    }
    if combat.blockers_declared {
        return Err(illegal(BLOCKERS_ALREADY_DECLARED));
    }
    Ok(())
}

/// CR 506.2
pub(crate) fn is_defending(combat: &CombatState, player_id: &str) -> bool {
    combat
        .attackers
        .iter()
        .any(|attacker| matches!(&attacker.target, AttackTarget::Player(id) if id == player_id))
}

/// CR 601.2c: one legal target for each requirement, in order.
pub(crate) fn check_targets(
    state: &GameState,
    controller: &str,
    requirements: &[Vec<TargetKind>],
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    if targets.len() != requirements.len() {
        return Err(ActionError::Illegal(format!(
            "{} target(s) required, got {}",
            requirements.len(),
            targets.len()
        )));
    }
    let all_legal = requirements
        .iter()
        .zip(targets)
        .all(|(kinds, target)| is_legal_target(state, controller, kinds, target));
    if !all_legal {
        return Err(illegal(ILLEGAL_TARGET));
    }
    Ok(())
}

/// CR 115.1: whether a spell or ability that `controller` controls can
/// target `target` as one of `kinds`. A permanent is read after continuous
/// effects (CR 613).
/// TODO: CR 702.16, protection
pub(crate) fn is_legal_target(
    state: &GameState,
    controller: &str,
    kinds: &[TargetKind],
    target: &SpellTarget,
) -> bool {
    kinds
        .iter()
        .any(|kind| target_is_kind(state, controller, target, kind))
}

fn target_is_kind(
    state: &GameState,
    controller: &str,
    target: &SpellTarget,
    kind: &TargetKind,
) -> bool {
    match (kind, target) {
        (TargetKind::Player, SpellTarget::Player(player_id)) => {
            state.living_turn_order.contains(player_id)
        }
        (TargetKind::Extended(ExtendedTargetKind::Opponent), SpellTarget::Player(player_id)) => {
            state.living_turn_order.contains(player_id) && player_id != controller
        }
        (
            TargetKind::Extended(ExtendedTargetKind::Restricted {
                kind,
                controller: controlled_by,
                filters,
            }),
            target,
        ) => {
            target_is_kind(state, controller, target, kind)
                && match target {
                    SpellTarget::Object(object_id) => {
                        let target_controller = state
                            .objects
                            .get(object_id)
                            .map(|card| card.controller().as_str());
                        controller_matches(controlled_by, target_controller, controller)
                            && object_matches_filters(state, *object_id, filters)
                    }
                    SpellTarget::Player(player_id) => {
                        controller_matches(controlled_by, Some(player_id), controller)
                    }
                }
        }
        (_, SpellTarget::Player(_)) => false,
        (kind, SpellTarget::Object(object_id)) => {
            object_is_kind(state, controller, *object_id, kind)
        }
    }
}

fn controller_matches(filter: &ControllerFilter, player: Option<&str>, you: &str) -> bool {
    match filter {
        ControllerFilter::You => player == Some(you),
        ControllerFilter::Opponent => player.is_some_and(|player| player != you),
        ControllerFilter::Any => true,
    }
}

fn object_is_kind(
    state: &GameState,
    controller: &str,
    object_id: ObjectId,
    kind: &TargetKind,
) -> bool {
    match kind {
        TargetKind::Player | TargetKind::Extended(ExtendedTargetKind::Opponent) => false,
        TargetKind::Spell => state.stack.contains(&object_id),
        TargetKind::Permanent => is_targetable_permanent(state, controller, object_id),
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => {
            matches!(state.find_zone(object_id), Some((ZoneType::Graveyard, _)))
        }
        TargetKind::Extended(ExtendedTargetKind::Restricted { .. }) => {
            target_is_kind(state, controller, &SpellTarget::Object(object_id), kind)
        }
        typed => {
            is_targetable_permanent(state, controller, object_id)
                && state.effective_card(object_id).is_some_and(|effective| {
                    PERMANENT_TARGET_TYPES
                        .iter()
                        .any(|(target_kind, card_type)| {
                            target_kind == typed && effective.card_types.contains(card_type)
                        })
                })
        }
    }
}

/// CR 702.11b: a permanent with hexproof cannot be the target of a spell or
/// ability that an opponent controls.
fn is_targetable_permanent(state: &GameState, controller: &str, object_id: ObjectId) -> bool {
    if !state.battlefield.contains(&object_id) {
        return false;
    }
    let Some(card) = state.objects.get(&object_id) else {
        return false;
    };
    card.controller() == controller || !state.has_effective_keyword(object_id, &Keyword::Hexproof)
}

/// Every player, permanent, spell, and card in a graveyard that `controller`
/// can target as one of `kinds`, in turn order and then in object order.
pub(crate) fn legal_targets(
    state: &GameState,
    controller: &str,
    kinds: &[TargetKind],
) -> Vec<SpellTarget> {
    let players = state
        .living_turn_order
        .iter()
        .cloned()
        .map(SpellTarget::Player);
    let permanents = state.battlefield.iter().copied().map(SpellTarget::Object);
    let spells = state
        .stack
        .entries()
        .iter()
        .filter_map(|entry| match entry.kind {
            StackEntryKind::Spell { object_id } => Some(SpellTarget::Object(object_id)),
            StackEntryKind::Ability { .. } => None,
        });
    let graveyard_cards = state
        .player_zones
        .values()
        .flat_map(|zones| zones.graveyard.iter().copied())
        .map(SpellTarget::Object);
    players
        .chain(permanents)
        .chain(spells)
        .chain(graveyard_cards)
        .filter(|target| is_legal_target(state, controller, kinds, target))
        .collect()
}
