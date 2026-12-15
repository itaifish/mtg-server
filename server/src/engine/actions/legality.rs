use crate::game::ability::{all_activated, AbilityCost, ActivatedAbility};
use crate::game::card::{CardInstance, CardType, ObjectId};
use crate::game::effect::TargetKind;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaCost;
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
    card: &CardInstance,
) -> Result<(), ActionError> {
    let is_instant = card.definition.card_types.contains(&CardType::Instant);
    if is_instant || card.has_keyword(&Keyword::Flash) {
        check_priority(state, player_id)
    } else {
        check_sorcery_speed(state, player_id)
    }
}

/// CR 601.2: whether the player can start to cast the card now. The targets
/// and the payment are checked as the spell is cast.
/// CR 305.9: a land has no mana cost and cannot be cast.
pub(crate) fn check_castable<'a>(
    state: &'a GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(&'a CardInstance, &'a ManaCost), ActionError> {
    check_priority(state, player_id)?;
    if !state.is_in_hand(player_id, object_id) {
        return Err(illegal(NOT_IN_HAND));
    }
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    let mana_cost = card
        .definition
        .mana_cost
        .as_ref()
        .ok_or_else(|| illegal(NO_MANA_COST))?;
    check_spell_timing(state, player_id, card)?;
    Ok((card, mana_cost))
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
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.card_types.contains(&CardType::Land));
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
    let ability = all_activated(&card.definition, ZoneType::Battlefield)
        .into_iter()
        .nth(ability_index)
        .ok_or_else(|| illegal(INVALID_ABILITY_INDEX))?;
    if !ability.is_mana_ability {
        return Err(illegal(NOT_A_MANA_ABILITY));
    }
    super::activate::can_pay_costs(state, player_id, object_id, &ability.costs)?;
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
            // CR 302.6
            let is_creature = card.definition.card_types.contains(&CardType::Creature);
            if is_creature && card.is_summoning_sick() {
                return Err(illegal(SUMMONING_SICK));
            }
            Ok(())
        }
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
    if !is_defending(state, combat, player_id) {
        return Err(illegal(NOT_DEFENDING_PLAYER));
    }
    if combat.blockers_declared {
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
/// target `target` as one of `kinds`.
/// TODO: CR 702.16, protection
pub(crate) fn is_legal_target(
    state: &GameState,
    controller: &str,
    kinds: &[TargetKind],
    target: &SpellTarget,
) -> bool {
    match target {
        SpellTarget::Player(player_id) => {
            kinds.contains(&TargetKind::Player) && state.living_turn_order.contains(player_id)
        }
        SpellTarget::Object(object_id) => kinds
            .iter()
            .any(|kind| object_is_kind(state, controller, *object_id, kind)),
    }
}

fn object_is_kind(
    state: &GameState,
    controller: &str,
    object_id: ObjectId,
    kind: &TargetKind,
) -> bool {
    match kind {
        TargetKind::Player => false,
        TargetKind::Spell => state.stack.contains(&object_id),
        TargetKind::Permanent => targetable_permanent(state, controller, object_id).is_some(),
        typed => targetable_permanent(state, controller, object_id).is_some_and(|card| {
            PERMANENT_TARGET_TYPES
                .iter()
                .any(|(target_kind, card_type)| {
                    target_kind == typed && card.definition.card_types.contains(card_type)
                })
        }),
    }
}

/// CR 702.11b: a permanent with hexproof cannot be the target of a spell or
/// ability that an opponent controls.
fn targetable_permanent<'a>(
    state: &'a GameState,
    controller: &str,
    object_id: ObjectId,
) -> Option<&'a CardInstance> {
    if !state.battlefield.contains(&object_id) {
        return None;
    }
    let card = state.objects.get(&object_id)?;
    let is_hexproof_from_controller =
        card.has_keyword(&Keyword::Hexproof) && card.controller() != controller;
    (!is_hexproof_from_controller).then_some(card)
}

/// Every player, permanent, and spell that `controller` can target as one of
/// `kinds`, in turn order and then in object order.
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
    players
        .chain(permanents)
        .chain(spells)
        .filter(|target| is_legal_target(state, controller, kinds, target))
        .collect()
}
