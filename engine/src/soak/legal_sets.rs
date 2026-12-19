//! Checks that the targets, the choices, the attackers and the blockers the
//! engine lists are the ones its action functions accept. Each check runs
//! on copies of the game.

use std::ops::AddAssign;

use crate::engine::actions::cast::WAY_NOT_AVAILABLE;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::state::{DecisionKind, GameState, GameStatus};

use super::mana::{mana_sources, survivable_sources};

mod attackers;
mod blockers;
mod choices;
mod report;
mod subject;
mod targets;
mod trial;
mod unlisted;

#[cfg(test)]
mod tests_blockers;
#[cfg(test)]
mod tests_choices;
#[cfg(test)]
mod tests_modal_x_above_trial;
#[cfg(test)]
mod tests_modes;
#[cfg(test)]
mod tests_related_targets;
#[cfg(test)]
mod tests_unlisted;
#[cfg(test)]
mod tests_ways;
#[cfg(test)]
mod tests_x_above_trial;
#[cfg(test)]
mod tests_x_values;

pub(crate) use report::{play_checked, soak_legal_sets};

/// How a list and the action function disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mismatch {
    /// The engine listed the target and refused the action with it.
    ListedTargetRefused,
    /// The engine did not list the target and accepted the action with it.
    UnlistedTargetAccepted,
    /// The engine listed a bestow target for a card that has no bestow
    /// cost to pay now.
    ListedBestowUnavailable,
    /// The engine listed the declaration and refused the one with only the
    /// creatures that must attack (CR 508.1d).
    ListedDeclarationRefused,
    ListedAttackerRefused,
    UnlistedAttackerAccepted,
    /// The engine listed the player or planeswalker and refused an attack
    /// on it.
    ListedAttackTargetRefused,
    UnlistedAttackTargetAccepted,
    /// The engine listed the choice of a pending decision and refused it.
    ListedChoiceRefused,
    UnlistedChoiceAccepted,
    /// The pending decision leaves out a player or object that the target
    /// rules allow for it.
    UnlistedChoiceLegal,
    /// CR 509.1: the engine refused a declaration of no blockers.
    NoBlockersRefused,
    /// The engine refused a block that the blocking rules allow.
    LegalBlockRefused,
    /// The engine accepted a block that the blocking rules forbid.
    IllegalBlockAccepted,
    /// CR 509.1a: the engine listed the blocker of an attacker and refused
    /// a block by it with enough other listed blockers.
    ListedBlockerRefused,
    UnlistedBlockerAccepted,
    /// CR 601.2c: the engine refused the action with the fewest targets it
    /// listed.
    FewestTargetsRefused,
    /// The engine accepted the action with fewer targets than it listed
    /// as the fewest.
    FewerTargetsAccepted,
    /// CR 601.2c: the engine did not list the spell and accepted it with
    /// the fewest targets it takes.
    UnlistedSpellAccepted,
    /// The engine panicked during a check.
    Panic,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Disagreement {
    pub(crate) mismatch: Mismatch,
    /// What the player did, such as "casting Lightning Bolt".
    pub(crate) action: String,
    /// The target or the attacker, without its object id, so the same
    /// disagreement in two games reads the same.
    pub(crate) subject: String,
    /// What the engine answered.
    pub(crate) answer: String,
}

/// How much the checks covered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    /// Game states with a list to check.
    pub(crate) states: u64,
    pub(crate) casts: u64,
    /// Cast actions with the target of a bestowed spell (CR 702.103a).
    pub(crate) bestow_casts: u64,
    pub(crate) abilities: u64,
    pub(crate) listed_targets: u64,
    pub(crate) unlisted_targets: u64,
    /// Trials that had no mana to pay with in play, so the check filled
    /// the pool of the copy.
    pub(crate) filled_pools: u64,
    /// Trials that could not pay even with a filled pool, such as a life
    /// payment at too low a life total.
    pub(crate) unpaid: u64,
    /// Trials that stopped at a refusal that tapping caused, or at a choice
    /// with no smallest answer.
    pub(crate) unsettled: u64,
    /// Unlisted targets whose trials stopped before the target check, even
    /// with a filled pool, so nothing showed whether the engine refuses them.
    pub(crate) unsettled_unlisted: u64,
    /// Actions whose fewest targets and one fewer were tried.
    pub(crate) target_counts: u64,
    /// Ways to cast a spell with targets that the engine did not list.
    pub(crate) unlisted_spells: u64,
    /// Pending decisions that choose players or objects.
    pub(crate) choice_decisions: u64,
    pub(crate) listed_choices: u64,
    pub(crate) unlisted_choices: u64,
    /// Listed choices that every tried answer broke a rule that the
    /// decision does not state, such as lethal damage before trample.
    pub(crate) unsettled_choices: u64,
    pub(crate) declarations: u64,
    pub(crate) listed_attackers: u64,
    pub(crate) unlisted_attackers: u64,
    pub(crate) attack_targets: u64,
    pub(crate) block_declarations: u64,
    /// Pairs of a possible blocker and an attacker.
    pub(crate) blocks: u64,
}

impl AddAssign for Tally {
    fn add_assign(&mut self, other: Self) {
        self.states += other.states;
        self.casts += other.casts;
        self.bestow_casts += other.bestow_casts;
        self.abilities += other.abilities;
        self.listed_targets += other.listed_targets;
        self.unlisted_targets += other.unlisted_targets;
        self.filled_pools += other.filled_pools;
        self.unpaid += other.unpaid;
        self.unsettled += other.unsettled;
        self.unsettled_unlisted += other.unsettled_unlisted;
        self.target_counts += other.target_counts;
        self.unlisted_spells += other.unlisted_spells;
        self.choice_decisions += other.choice_decisions;
        self.listed_choices += other.listed_choices;
        self.unlisted_choices += other.unlisted_choices;
        self.unsettled_choices += other.unsettled_choices;
        self.declarations += other.declarations;
        self.listed_attackers += other.listed_attackers;
        self.unlisted_attackers += other.unlisted_attackers;
        self.attack_targets += other.attack_targets;
        self.block_declarations += other.block_declarations;
        self.blocks += other.blocks;
    }
}

fn is_modal(state: &GameState, object_id: ObjectId) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.casting.modes.is_some())
}

fn has_a_list(state: &GameState, action: &LegalAction) -> bool {
    match action {
        LegalAction::CastSpell {
            object_id,
            target_requirements,
            bestow_target,
            ..
        } => {
            !target_requirements.is_empty()
                || bestow_target.is_some()
                || is_modal(state, *object_id)
        }
        LegalAction::ActivateAbility {
            target_requirements,
            ..
        } => !target_requirements.is_empty(),
        LegalAction::DeclareAttackers { .. } | LegalAction::DeclareBlockers { .. } => true,
        _ => false,
    }
}

fn bestow_unavailable(state: &GameState, object_id: ObjectId) -> Disagreement {
    let card = state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.as_str())
        .unwrap_or_default();
    Disagreement {
        mismatch: Mismatch::ListedBestowUnavailable,
        action: format!("casting {card} with bestow"),
        subject: String::new(),
        answer: WAY_NOT_AVAILABLE.to_string(),
    }
}

/// Checks the lists of every player who can act. A game that waits on a
/// choice of players or objects has that choice checked, and lists nothing
/// else.
pub(crate) fn check_state(state: &GameState, tally: &mut Tally) -> Vec<Disagreement> {
    if state.status != GameStatus::InProgress {
        return vec![];
    }
    if let Some(decision) = &state.pending_decision {
        if !matches!(decision.kind, DecisionKind::ChooseObjects { .. }) {
            return vec![];
        }
        tally.choice_decisions += 1;
        return choices::check(state, decision, tally);
    }
    let mut found = vec![];
    for player in &state.living_turn_order {
        let actions = for_player(state, player);
        found.extend(check_actions(state, player, &actions, tally));
    }
    found
}

/// Checks the lists in `actions`, which the engine listed for `player`.
pub(crate) fn check_actions(
    state: &GameState,
    player: &str,
    actions: &[LegalAction],
    tally: &mut Tally,
) -> Vec<Disagreement> {
    let all_sources = || survivable_sources(state, player, mana_sources(actions));
    let unlisted = unlisted::check(state, player, actions, all_sources, tally);
    if !actions.iter().any(|action| has_a_list(state, action)) {
        return unlisted;
    }
    tally.states += 1;
    let sources = all_sources();
    let mut found = unlisted;
    for action in actions {
        match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                fewest_targets,
                mana_cost,
                bestow_target,
                ..
            } => {
                if target_requirements.is_empty() {
                    for way in targets::modal(state, player, *object_id, mana_cost, &sources) {
                        tally.casts += 1;
                        found.extend(way.check(tally));
                    }
                } else {
                    let ways = targets::cast(
                        state,
                        player,
                        *object_id,
                        (target_requirements, *fewest_targets),
                        mana_cost,
                        &sources,
                    );
                    for way in ways {
                        tally.casts += 1;
                        found.extend(way.check(tally));
                        found.extend(way.check_count(tally));
                    }
                }
                if let Some(requirement) = bestow_target {
                    tally.bestow_casts += 1;
                    match targets::bestow(state, player, *object_id, requirement, &sources) {
                        Some(bestow) => found.extend(bestow.check(tally)),
                        None => found.push(bestow_unavailable(state, *object_id)),
                    }
                }
            }
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                fewest_targets,
                costs,
                ..
            } if !target_requirements.is_empty() => {
                tally.abilities += 1;
                let ability = targets::ability(
                    state,
                    player,
                    (*object_id, *ability_index),
                    (target_requirements, *fewest_targets),
                    costs,
                    &sources,
                );
                found.extend(ability.check(tally));
                found.extend(ability.check_count(tally));
            }
            LegalAction::DeclareAttackers {
                attack_targets,
                attackers,
            } => {
                tally.declarations += 1;
                found.extend(attackers::check(
                    state,
                    player,
                    attack_targets,
                    attackers,
                    tally,
                ));
            }
            LegalAction::DeclareBlockers { options } => {
                tally.block_declarations += 1;
                found.extend(blockers::check(state, player, options, tally));
            }
            _ => {}
        }
    }
    found
}
