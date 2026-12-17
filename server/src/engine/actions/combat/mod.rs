use std::collections::BTreeSet;

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::event::GameEvent;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{
    AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState, MENACE_MINIMUM_BLOCKERS,
};

use super::legality::is_defending;
use super::{check_state_and_triggers, process_auto_passes, validate_player, ActionError};

mod damage_assignment;

pub(crate) use damage_assignment::answer_damage_division;

pub(crate) const NOT_DECLARE_ATTACKERS_STEP: &str = "not in declare attackers step";
pub(crate) const NO_PRIORITY: &str = "you don't have priority";
pub(crate) const NOT_ACTIVE_PLAYER: &str = "only the active player can declare attackers";
pub(crate) const ATTACKERS_ALREADY_DECLARED: &str = "attackers have already been declared";
pub(crate) const ATTACKER_NOT_FOUND: &str = "attacker not found";
pub(crate) const ATTACKER_NOT_ON_BATTLEFIELD: &str = "attacker is not on the battlefield";
pub(crate) const ATTACKER_DECLARED_TWICE: &str =
    "a creature can't be declared as an attacker twice";
pub(crate) const NOT_YOUR_CREATURE: &str = "you don't control this creature";
pub(crate) const ATTACKER_NOT_CREATURE: &str = "only creatures can attack";
pub(crate) const ATTACKER_TAPPED: &str = "tapped creatures can't attack";
pub(crate) const ATTACKER_SUMMONING_SICK: &str = "creature has summoning sickness";
pub(crate) const ATTACKER_HAS_DEFENDER: &str = "creatures with defender can't attack";
pub(crate) const CREATURES_CANT_ATTACK: &str = "an effect says creatures can't attack this turn";
pub(crate) const CREATURE_POWER_EXCEEDS_HAND_SIZE: &str =
    "that creature's power is greater than the number of cards in hand";
pub(crate) const MUST_ATTACK: &str = "a creature that attacks each combat if able must attack";
pub(crate) const CANNOT_ATTACK_SELF: &str = "a player can't attack themself";
pub(crate) const INVALID_ATTACK_TARGET: &str = "invalid attack target";
pub(crate) const ATTACK_TARGET_NOT_ON_BATTLEFIELD: &str =
    "the attack target is not on the battlefield";
pub(crate) const ATTACK_TARGET_NOT_PLANESWALKER: &str = "the attack target is not a planeswalker";
pub(crate) const ATTACK_TARGET_NOT_BATTLE: &str = "the attack target is not a battle";
pub(crate) const CANNOT_ATTACK_OWN_PERMANENT: &str =
    "a creature can't attack a permanent its controller controls";

pub(crate) const NOT_DECLARE_BLOCKERS_STEP: &str = "not in declare blockers step";
pub(crate) const NO_COMBAT: &str = "no combat in progress";
pub(crate) const NOT_DEFENDING_PLAYER: &str = "you are not a defending player";
pub(crate) const BLOCKERS_ALREADY_DECLARED: &str = "blockers have already been declared";
pub(crate) const BLOCKER_NOT_FOUND: &str = "blocker not found";
pub(crate) const BLOCKER_NOT_ON_BATTLEFIELD: &str = "blocker is not on the battlefield";
pub(crate) const BLOCKER_DECLARED_TWICE: &str = "a creature can't block more than one attacker";
pub(crate) const BLOCKER_NOT_CREATURE: &str = "only creatures can block";
pub(crate) const BLOCKER_TAPPED: &str = "tapped creatures can't block";
pub(crate) const NOT_AN_ATTACKER: &str = "not blocking a valid attacker";
pub(crate) const ATTACKER_NOT_ATTACKING_YOU: &str =
    "a creature can only block an attacker that attacks you, a planeswalker you control, or a \
     battle you protect";
pub(crate) const BLOCKER_CANNOT_BLOCK_FLYING: &str =
    "a creature with flying can only be blocked by creatures with flying or reach";
pub(crate) const BLOCKER_PROTECTED: &str =
    "this creature can't block a creature with protection from its color";
pub(crate) const ATTACKER_UNBLOCKABLE: &str = "that creature can't be blocked";
pub(crate) const BLOCKER_CANT_BLOCK: &str = "this creature can't block";
pub(crate) const ATTACKER_CANT_ATTACK: &str = "this creature can't attack";
pub(crate) const RING_BEARER_EVADES: &str =
    "a Ring-bearer can't be blocked by creatures with greater power";
pub(crate) const BLOCKER_ONLY_BLOCKS_FLYERS: &str =
    "this creature can block only creatures with flying";
pub(crate) const MENACE_NEEDS_TWO_BLOCKERS: &str =
    "a creature with menace can't be blocked by only one creature";

pub(crate) const TOO_FEW_BLOCKERS: &str =
    "that creature can't be blocked except by more creatures than this";
pub(crate) const ATTACKER_HAS_LANDWALK: &str =
    "a creature with landwalk can't be blocked while you control a land of that type";

fn illegal(message: &str) -> ActionError {
    ActionError::Illegal(message.into())
}

/// CR 508.1: the active player declares attackers once, as a turn-based
/// action of the declare attackers step.
pub fn declare_attackers(
    state: &mut GameState,
    player_id: &str,
    attackers: Vec<AttackerInfo>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;

    if !matches!(state.phase, Phase::Combat(CombatStep::DeclareAttackers)) {
        return Err(illegal(NOT_DECLARE_ATTACKERS_STEP));
    }
    if !state.has_priority(player_id) {
        return Err(illegal(NO_PRIORITY));
    }
    if state.active_player().id != player_id {
        return Err(illegal(NOT_ACTIVE_PLAYER));
    }
    if state.combat.is_some() {
        return Err(illegal(ATTACKERS_ALREADY_DECLARED));
    }

    let mut declared = BTreeSet::new();
    for attacker in &attackers {
        if !declared.insert(attacker.object_id) {
            return Err(illegal(ATTACKER_DECLARED_TWICE));
        }
        validate_attacker(state, player_id, attacker.object_id)?;
        validate_attack_target(state, player_id, &attacker.target)?;
    }

    // CR 508.1d: a creature that attacks each combat if able and can
    // attack is among the attackers.
    let held_back = required_attackers(state, player_id)
        .into_iter()
        .any(|required| !declared.contains(&required));
    if held_back {
        return Err(illegal(MUST_ATTACK));
    }

    // CR 508.1f
    for attacker in &attackers {
        let stays_untapped = state.has_effective_keyword(attacker.object_id, &Keyword::Vigilance);
        if let Some(card) = state.objects.get_mut(&attacker.object_id) {
            // CR 702.20b
            if !stays_untapped {
                card.tapped = true;
            }
        }
    }

    let attack_pairs: Vec<(ObjectId, AttackTarget)> = attackers
        .iter()
        .map(|a| (a.object_id, a.target.clone()))
        .collect();
    for (attacker, _) in &attack_pairs {
        state.turn_trackers.record_attack(*attacker);
    }

    state.combat = Some(CombatState {
        attackers,
        ..Default::default()
    });

    // CR 508.1m: abilities that trigger on attackers being declared trigger
    // only if a creature attacks.
    if !attack_pairs.is_empty() {
        state.emit_event(&GameEvent::Attacking {
            player_id: player_id.to_string(),
            attackers: attack_pairs,
        });
    }

    state.record_action();
    check_state_and_triggers(state);
    Ok(())
}

/// CR 508.1d: the creatures of `player_id` that attack each combat if able
/// and that no rule or effect stops from attacking now.
pub(crate) fn required_attackers(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.has_effective_keyword(*object_id, &Keyword::AttacksEachCombat)
                && validate_attacker(state, player_id, *object_id).is_ok()
        })
        .collect()
}

/// CR 508.1a: the creatures of `player_id` that no rule or effect stops
/// from attacking now, in object order.
pub(crate) fn legal_attackers(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| validate_attacker(state, player_id, *object_id).is_ok())
        .collect()
}

/// CR 508.1d: the active player has not declared attackers yet and
/// controls a creature that must attack, so declaring none is illegal.
pub(crate) fn must_declare_attackers(state: &GameState, player_id: &str) -> bool {
    matches!(state.phase, Phase::Combat(CombatStep::DeclareAttackers))
        && state.combat.is_none()
        && state.active_player().id == player_id
        && !required_attackers(state, player_id).is_empty()
}

/// CR 508.1a: an attacker is an untapped creature that the active player
/// controls and that has haste or has been under that player's control since
/// the turn began.
fn validate_attacker(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(ATTACKER_NOT_FOUND))?;

    if !state.battlefield.contains(&object_id) {
        return Err(illegal(ATTACKER_NOT_ON_BATTLEFIELD));
    }
    if card.controller() != player_id {
        return Err(illegal(NOT_YOUR_CREATURE));
    }
    let effective = state
        .effective_card(object_id)
        .ok_or_else(|| illegal(ATTACKER_NOT_FOUND))?;
    if !effective.card_types.contains(&CardType::Creature) {
        return Err(illegal(ATTACKER_NOT_CREATURE));
    }
    if card.tapped {
        return Err(illegal(ATTACKER_TAPPED));
    }
    // CR 302.6, 702.10b
    if card.summoning_sick && !effective.has_keyword(&Keyword::Haste) {
        return Err(illegal(ATTACKER_SUMMONING_SICK));
    }
    // CR 702.3b
    if effective.has_keyword(&Keyword::Defender) {
        return Err(illegal(ATTACKER_HAS_DEFENDER));
    }
    // CR 508.1c
    if effective.has_keyword(&Keyword::CantAttack) {
        return Err(illegal(ATTACKER_CANT_ATTACK));
    }
    if state.creatures_cant_attack() {
        return Err(illegal(CREATURES_CANT_ATTACK));
    }
    if state.attack_prohibited_by_hand_size(object_id) {
        return Err(illegal(CREATURE_POWER_EXCEEDS_HAND_SIZE));
    }
    Ok(())
}

/// CR 506.2, 508.1a: a creature attacks an opponent, or a planeswalker or
/// battle controlled by an opponent. It cannot attack its controller.
fn validate_attack_target(
    state: &GameState,
    player_id: &str,
    target: &AttackTarget,
) -> Result<(), ActionError> {
    match target {
        AttackTarget::Player(target_player) => {
            if target_player == player_id {
                return Err(illegal(CANNOT_ATTACK_SELF));
            }
            if !state.living_turn_order.iter().any(|id| id == target_player) {
                return Err(illegal(INVALID_ATTACK_TARGET));
            }
            Ok(())
        }
        AttackTarget::Planeswalker(object_id) => {
            validate_attacked_permanent(state, player_id, *object_id, CardType::Planeswalker)
                .map_err(|error| match error {
                    AttackTargetError::NotOnBattlefield => {
                        illegal(ATTACK_TARGET_NOT_ON_BATTLEFIELD)
                    }
                    AttackTargetError::WrongType => illegal(ATTACK_TARGET_NOT_PLANESWALKER),
                    AttackTargetError::ControlledByAttacker => illegal(CANNOT_ATTACK_OWN_PERMANENT),
                })
        }
        AttackTarget::Battle(object_id) => {
            validate_attacked_permanent(state, player_id, *object_id, CardType::Battle).map_err(
                |error| match error {
                    AttackTargetError::NotOnBattlefield => {
                        illegal(ATTACK_TARGET_NOT_ON_BATTLEFIELD)
                    }
                    AttackTargetError::WrongType => illegal(ATTACK_TARGET_NOT_BATTLE),
                    AttackTargetError::ControlledByAttacker => illegal(CANNOT_ATTACK_OWN_PERMANENT),
                },
            )
        }
    }
}

enum AttackTargetError {
    NotOnBattlefield,
    WrongType,
    ControlledByAttacker,
}

fn validate_attacked_permanent(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    card_type: CardType,
) -> Result<(), AttackTargetError> {
    if !state.battlefield.contains(&object_id) {
        return Err(AttackTargetError::NotOnBattlefield);
    }
    let card = state
        .objects
        .get(&object_id)
        .ok_or(AttackTargetError::NotOnBattlefield)?;
    if card.controller() == player_id {
        return Err(AttackTargetError::ControlledByAttacker);
    }
    let has_type = state
        .effective_card(object_id)
        .is_some_and(|effective| effective.card_types.contains(&card_type));
    if !has_type {
        return Err(AttackTargetError::WrongType);
    }
    Ok(())
}

/// CR 509.1: the defending player declares blockers once, as a turn-based
/// action of the declare blockers step. The defending player does not need
/// priority to do so.
pub fn declare_blockers(
    state: &mut GameState,
    player_id: &str,
    blockers: Vec<BlockerInfo>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;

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

    // CR 509.1a: each blocker blocks one attacker.
    let mut declared = BTreeSet::new();
    for blocker in &blockers {
        if !declared.insert(blocker.object_id) {
            return Err(illegal(BLOCKER_DECLARED_TWICE));
        }
        validate_blocker(state, combat, player_id, blocker)?;
    }
    validate_blocker_counts(state, combat, &blockers)?;

    let defending = defending_players(state, combat);
    let blocks: Vec<(ObjectId, ObjectId)> = blockers
        .iter()
        .map(|blocker| (blocker.blocking, blocker.object_id))
        .collect();
    let combat = state.combat.as_mut().ok_or_else(|| illegal(NO_COMBAT))?;
    combat.blockers.extend(blockers);
    combat.blockers_declared_by.insert(player_id.to_string());
    combat.blockers_declared = defending
        .iter()
        .all(|defender| combat.blockers_declared_by.contains(defender));
    let all_declared = combat.blockers_declared;
    for (attacker, blocker) in blocks {
        state.emit_event(&GameEvent::BecameBlocked {
            attacker,
            blocker,
            controller: player_id.to_string(),
        });
    }

    state.record_action();
    if !all_declared {
        return Ok(());
    }

    // CR 509.2: the active player gets priority after blockers are declared.
    // CR 117.5: state-based actions are performed and triggered abilities go
    // on the stack before that player gets it.
    state.reset_priority_to_active();
    check_state_and_triggers(state);
    process_auto_passes(state)
}

/// CR 509.1a, 509.1b: the creatures that may block one attacker, and the
/// fewest that may block it together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockOption {
    pub attacker: ObjectId,
    pub blockers: Vec<ObjectId>,
    pub minimum_blockers: usize,
}

/// `validate_blocker` decides both this list and `declare_blockers`, so the
/// two cannot disagree about a blocker.
pub(crate) fn block_options(state: &GameState, player_id: &str) -> Vec<BlockOption> {
    let Some(combat) = &state.combat else {
        return vec![];
    };
    let candidates: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
        })
        .collect();
    combat
        .attackers
        .iter()
        .filter(|attacker| defender_of(state, &attacker.target).as_deref() == Some(player_id))
        .map(|attacker| BlockOption {
            attacker: attacker.object_id,
            blockers: candidates
                .iter()
                .copied()
                .filter(|&object_id| {
                    let block = BlockerInfo {
                        object_id,
                        blocking: attacker.object_id,
                        removed: false,
                    };
                    validate_blocker(state, combat, player_id, &block).is_ok()
                })
                .collect(),
            minimum_blockers: state.minimum_blockers(attacker.object_id),
        })
        .collect()
}

/// CR 506.2: the player a creature attacks, the controller of the
/// planeswalker it attacks, or the protector of the battle it attacks.
fn defender_of(state: &GameState, target: &AttackTarget) -> Option<PlayerId> {
    match target {
        AttackTarget::Player(player_id) => Some(player_id.clone()),
        AttackTarget::Planeswalker(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
        AttackTarget::Battle(object_id) => state
            .objects
            .get(object_id)
            .and_then(|card| card.protector.clone()),
    }
}

/// CR 509.1: each defending player declares blockers. The step waits until
/// all of them have.
fn defending_players(state: &GameState, combat: &CombatState) -> BTreeSet<PlayerId> {
    combat
        .attackers
        .iter()
        .filter_map(|attacker| defender_of(state, &attacker.target))
        .filter(|player_id| state.living_turn_order.contains(player_id))
        .collect()
}

/// CR 509.1a: a blocker is an untapped creature that the defending player
/// controls, and it blocks an attacking creature.
/// CR 509.1b: a block that an evasion ability of the attacker forbids is
/// illegal.
fn validate_blocker(
    state: &GameState,
    combat: &CombatState,
    player_id: &str,
    blocker: &BlockerInfo,
) -> Result<(), ActionError> {
    let card = state
        .objects
        .get(&blocker.object_id)
        .ok_or_else(|| illegal(BLOCKER_NOT_FOUND))?;

    if !state.battlefield.contains(&blocker.object_id) {
        return Err(illegal(BLOCKER_NOT_ON_BATTLEFIELD));
    }
    if card.controller() != player_id {
        return Err(illegal(NOT_YOUR_CREATURE));
    }
    let effective = state
        .effective_card(blocker.object_id)
        .ok_or_else(|| illegal(BLOCKER_NOT_FOUND))?;
    if !effective.card_types.contains(&CardType::Creature) {
        return Err(illegal(BLOCKER_NOT_CREATURE));
    }
    if card.tapped {
        return Err(illegal(BLOCKER_TAPPED));
    }

    let attacker = combat
        .attackers
        .iter()
        .find(|a| a.object_id == blocker.blocking)
        .ok_or_else(|| illegal(NOT_AN_ATTACKER))?;
    if defender_of(state, &attacker.target).as_deref() != Some(player_id) {
        return Err(illegal(ATTACKER_NOT_ATTACKING_YOU));
    }

    // CR 702.9b
    let attacker_has_flying = attacker_has_keyword(state, blocker.blocking, &Keyword::Flying);
    let can_block_flying =
        effective.has_keyword(&Keyword::Flying) || effective.has_keyword(&Keyword::Reach);
    if attacker_has_flying && !can_block_flying {
        return Err(illegal(BLOCKER_CANNOT_BLOCK_FLYING));
    }
    // CR 702.16f
    if state.is_protected_from(blocker.blocking, blocker.object_id) {
        return Err(illegal(BLOCKER_PROTECTED));
    }
    // CR 509.1b
    if attacker_has_keyword(state, blocker.blocking, &Keyword::Unblockable) {
        return Err(illegal(ATTACKER_UNBLOCKABLE));
    }
    if effective.has_keyword(&Keyword::CanBlockOnlyFlyers) && !attacker_has_flying {
        return Err(illegal(BLOCKER_ONLY_BLOCKS_FLYERS));
    }
    if effective.has_keyword(&Keyword::CantBlock) {
        return Err(illegal(BLOCKER_CANT_BLOCK));
    }
    // CR 701.54c
    if state.ring_stops_block(blocker.blocking, blocker.object_id) {
        return Err(illegal(RING_BEARER_EVADES));
    }
    if state.landwalk_evades(blocker.blocking, player_id) {
        return Err(illegal(ATTACKER_HAS_LANDWALK));
    }
    Ok(())
}

/// CR 702.111b, 509.1b: an attacker that needs a minimum number of
/// blockers is blocked by no creature or by at least that many.
fn validate_blocker_counts(
    state: &GameState,
    combat: &CombatState,
    blockers: &[BlockerInfo],
) -> Result<(), ActionError> {
    for attacker in &combat.attackers {
        let blocker_count = blockers
            .iter()
            .filter(|b| b.blocking == attacker.object_id)
            .count();
        let minimum = state.minimum_blockers(attacker.object_id);
        if blocker_count > 0 && blocker_count < minimum {
            let reason = if minimum == MENACE_MINIMUM_BLOCKERS {
                MENACE_NEEDS_TWO_BLOCKERS
            } else {
                TOO_FEW_BLOCKERS
            };
            return Err(illegal(reason));
        }
    }
    Ok(())
}

fn attacker_has_keyword(state: &GameState, attacker_id: ObjectId, keyword: &Keyword) -> bool {
    state.has_effective_keyword(attacker_id, keyword)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_attackers;
#[cfg(test)]
mod tests_attackers_required;
#[cfg(test)]
mod tests_block_options;
#[cfg(test)]
mod tests_blockers;
#[cfg(test)]
mod tests_blockers_priority;
#[cfg(test)]
mod tests_damage_division;
#[cfg(test)]
mod tests_first_strike;
#[cfg(test)]
mod tests_multiplayer_blocks;
#[cfg(test)]
mod tests_rules_core;
#[cfg(test)]
mod tests_support;
