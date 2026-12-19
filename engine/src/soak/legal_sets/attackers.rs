use crate::engine::actions::combat::{declare_attackers, required_attackers};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

use super::subject::{of_attack_target, of_object};
use super::trial::Scratch;
use super::{Disagreement, Mismatch, Tally};

/// The id of no player.
const NOBODY: &str = "nobody";
const DECLARING: &str = "declaring attackers";
const ACCEPTED: &str = "accepted";
const MUST_ATTACK_ONLY: &str = "only the creatures that must attack";

/// A declaration of attackers on copies of one game.
struct Declaration<'a> {
    state: &'a GameState,
    player: &'a str,
    /// CR 508.1d: the creatures in every declaration.
    required: Vec<ObjectId>,
}

impl Declaration<'_> {
    /// CR 508.1d: the creatures that must attack, and `attacker`, each
    /// attacking `target`.
    fn of(&self, attacker: Option<ObjectId>, target: &AttackTarget) -> Vec<AttackerInfo> {
        self.required
            .iter()
            .copied()
            .chain(attacker.filter(|attacker| !self.required.contains(attacker)))
            .map(|object_id| AttackerInfo {
                object_id,
                target: target.clone(),
            })
            .collect()
    }

    fn refusal(&self, attacker: Option<ObjectId>, target: &AttackTarget) -> Option<ActionError> {
        let mut trial = self.state.clone();
        declare_attackers(&mut trial, self.player, self.of(attacker, target)).err()
    }

    /// Whether the engine accepts the declaration. `declare_attackers`
    /// checks every attacker before it changes the game, so a copy that
    /// refused one is tried again.
    fn is_accepted(
        &self,
        scratch: &mut Scratch,
        attacker: Option<ObjectId>,
        target: &AttackTarget,
    ) -> bool {
        let attackers = self.of(attacker, target);
        let accepted = declare_attackers(scratch.game(), self.player, attackers).is_ok();
        if accepted {
            scratch.throw_away();
        }
        accepted
    }

    fn disagreement(&self, mismatch: Mismatch, subject: String, answer: &str) -> Disagreement {
        Disagreement {
            mismatch,
            action: DECLARING.to_string(),
            subject,
            answer: answer.to_string(),
        }
    }
}

/// Every player, planeswalker and battle a client could name as the
/// target of an attack, on the battlefield or not.
fn every_attack_target(state: &GameState) -> Vec<AttackTarget> {
    let players = state
        .players
        .iter()
        .map(|player| player.id.clone())
        .chain([NOBODY.to_string()])
        .map(AttackTarget::Player);
    let objects = || state.objects.keys().copied().chain([state.next_object_id]);
    players
        .chain(objects().map(AttackTarget::Planeswalker))
        .chain(objects().map(AttackTarget::Battle))
        .collect()
}

/// CR 508.1: each listed attacker is accepted with the creatures that must
/// attack, each listed attack target is accepted, and every other object
/// and attack target is refused.
pub(super) fn check(
    state: &GameState,
    player: &str,
    attack_targets: &[AttackTarget],
    attackers: &[ObjectId],
    tally: &mut Tally,
) -> Vec<Disagreement> {
    let Some(first_target) = attack_targets.first() else {
        return vec![];
    };
    let declaration = Declaration {
        state,
        player,
        required: required_attackers(state, player),
    };
    let mut found = vec![];

    if let Some(error) = declaration.refusal(None, first_target) {
        found.push(declaration.disagreement(
            Mismatch::ListedDeclarationRefused,
            MUST_ATTACK_ONLY.to_string(),
            &error.to_string(),
        ));
    }
    for &attacker in attackers {
        tally.listed_attackers += 1;
        if let Some(error) = declaration.refusal(Some(attacker), first_target) {
            found.push(declaration.disagreement(
                Mismatch::ListedAttackerRefused,
                of_object(state, player, attacker),
                &error.to_string(),
            ));
        }
    }
    let mut scratch = Scratch::new(state);
    let unlisted = state
        .objects
        .keys()
        .copied()
        .chain([state.next_object_id])
        .filter(|object_id| !attackers.contains(object_id));
    for attacker in unlisted {
        tally.unlisted_attackers += 1;
        if declaration.is_accepted(&mut scratch, Some(attacker), first_target) {
            found.push(declaration.disagreement(
                Mismatch::UnlistedAttackerAccepted,
                of_object(state, player, attacker),
                ACCEPTED,
            ));
        }
    }

    let Some(&first_attacker) = attackers.first() else {
        return found;
    };
    for target in attack_targets {
        tally.attack_targets += 1;
        if let Some(error) = declaration.refusal(Some(first_attacker), target) {
            found.push(declaration.disagreement(
                Mismatch::ListedAttackTargetRefused,
                of_attack_target(state, player, target),
                &error.to_string(),
            ));
        }
    }
    for target in every_attack_target(state)
        .iter()
        .filter(|target| !attack_targets.contains(target))
    {
        tally.attack_targets += 1;
        if declaration.is_accepted(&mut scratch, Some(first_attacker), target) {
            found.push(declaration.disagreement(
                Mismatch::UnlistedAttackTargetAccepted,
                of_attack_target(state, player, target),
                ACCEPTED,
            ));
        }
    }
    found
}
