//! Checks that the targets and the attackers the engine lists are the ones
//! its action functions accept. Each check runs on copies of the game.

use std::ops::AddAssign;

use crate::engine::actions::cast::WAY_NOT_AVAILABLE;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, GameStatus};

use super::mana::{mana_sources, survivable_sources};

mod attackers;
mod report;
mod subject;
mod targets;
mod trial;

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
    pub(crate) declarations: u64,
    pub(crate) listed_attackers: u64,
    pub(crate) unlisted_attackers: u64,
    pub(crate) attack_targets: u64,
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
        self.declarations += other.declarations;
        self.listed_attackers += other.listed_attackers;
        self.unlisted_attackers += other.unlisted_attackers;
        self.attack_targets += other.attack_targets;
    }
}

fn has_a_list(action: &LegalAction) -> bool {
    match action {
        LegalAction::CastSpell {
            target_requirements,
            bestow_target,
            ..
        } => !target_requirements.is_empty() || bestow_target.is_some(),
        LegalAction::ActivateAbility {
            target_requirements,
            ..
        } => !target_requirements.is_empty(),
        LegalAction::DeclareAttackers { .. } => true,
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
/// choice lists no targets and no attackers.
pub(crate) fn check_state(state: &GameState, tally: &mut Tally) -> Vec<Disagreement> {
    if state.status != GameStatus::InProgress || state.pending_decision.is_some() {
        return vec![];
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
    if !actions.iter().any(has_a_list) {
        return vec![];
    }
    tally.states += 1;
    let sources = survivable_sources(state, player, mana_sources(actions));
    let mut found = vec![];
    for action in actions {
        match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                mana_cost,
                bestow_target,
                ..
            } => {
                if !target_requirements.is_empty() {
                    tally.casts += 1;
                    let cast = targets::cast(
                        state,
                        player,
                        *object_id,
                        target_requirements,
                        mana_cost,
                        &sources,
                    );
                    found.extend(cast.into_iter().flat_map(|cast| cast.check(tally)));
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
                costs,
                ..
            } if !target_requirements.is_empty() => {
                tally.abilities += 1;
                let ability = targets::ability(
                    state,
                    player,
                    (*object_id, *ability_index),
                    target_requirements,
                    costs,
                    &sources,
                );
                found.extend(ability.check(tally));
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
            _ => {}
        }
    }
    found
}
