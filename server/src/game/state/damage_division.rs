use crate::game::card::ObjectId;
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::stack::SpellTarget;

use super::{
    AnswerContinuation, AttackerInfo, Continuation, DecisionKind, GameState, PendingDecision,
};

pub(crate) const NO_COMBAT_TO_DIVIDE: &str = "no combat in progress";
pub(crate) const NOT_AN_ATTACKER_TO_DIVIDE: &str = "the creature is not attacking";
pub(crate) const TRAMPLE_NEEDS_LETHAL_DAMAGE: &str =
    "every blocker must be assigned lethal damage before damage is assigned past it";

/// Sums a division, one entry per point of damage, by recipient.
pub(super) fn division_totals(division: &[SpellTarget]) -> Vec<(DamageTarget, u32)> {
    let mut totals: Vec<(SpellTarget, u32)> = vec![];
    for target in division {
        match totals.iter_mut().find(|(recipient, _)| recipient == target) {
            Some((_, amount)) => *amount += 1,
            None => totals.push((target.clone(), 1)),
        }
    }
    totals
        .into_iter()
        .map(|(recipient, amount)| (damage_target(recipient), amount))
        .collect()
}

fn damage_target(target: SpellTarget) -> DamageTarget {
    match target {
        SpellTarget::Player(player_id) => DamageTarget::Player(player_id),
        SpellTarget::Object(object_id) => DamageTarget::Object(object_id),
    }
}

fn spell_target(target: DamageTarget) -> SpellTarget {
    match target {
        DamageTarget::Player(player_id) => SpellTarget::Player(player_id),
        DamageTarget::Object(object_id) => SpellTarget::Object(object_id),
    }
}

impl GameState {
    /// CR 510.1c: the attacking player divides the damage of an attacker
    /// among its blockers. CR 702.19b: with trample, the player, planeswalker
    /// or battle it attacks can get damage too.
    pub(super) fn ask_damage_division(
        &mut self,
        attacker: &AttackerInfo,
        amount: u32,
        blockers: &[ObjectId],
        trample: bool,
    ) {
        let Some(card) = self.objects.get(&attacker.object_id) else {
            return;
        };
        let player_id = card.controller().clone();
        let prompt = format!(
            "Divide {amount} combat damage from {} among the creatures blocking it",
            card.definition.name
        );
        let mut legal: Vec<SpellTarget> =
            blockers.iter().copied().map(SpellTarget::Object).collect();
        if trample {
            if let Some(target) = self.attacker_damage_target(&attacker.target) {
                legal.push(spell_target(target));
            }
        }
        self.pending_decision = Some(PendingDecision {
            player_id,
            kind: DecisionKind::ChooseObjects {
                min: amount,
                max: amount,
                legal,
                reveal_hidden: false,
                allow_repeats: true,
            },
            prompt,
            continuation: Continuation::after(AnswerContinuation::CombatDamage {
                attacker: attacker.object_id,
            }),
        });
    }

    /// Records how `attacker` divides its combat damage. The pending
    /// decision already checked the amount and the recipients.
    /// - CR 510.1e: the assignment as a whole must follow the rules.
    /// - CR 702.19b: damage goes past the blockers only when each blocker is
    ///   assigned lethal damage, counting damage already marked on it and
    ///   damage other attackers assign to it (CR 510.1c).
    /// - CR 702.2c: any damage from a source with deathtouch is lethal.
    pub fn divide_combat_damage(
        &mut self,
        attacker: ObjectId,
        division: Vec<SpellTarget>,
    ) -> Result<(), &'static str> {
        let combat = self.combat.as_ref().ok_or(NO_COMBAT_TO_DIVIDE)?;
        if !combat
            .attackers
            .iter()
            .any(|info| info.object_id == attacker)
        {
            return Err(NOT_AN_ATTACKER_TO_DIVIDE);
        }
        let blockers = self.remaining_blockers(combat, attacker);
        let deathtouch = self.has_effective_keyword(attacker, &Keyword::Deathtouch);

        let mut assigned = self.assigned_by_other_attackers(combat, attacker);
        let mut assigns_past_blockers = false;
        for (target, amount) in division_totals(&division) {
            match target {
                DamageTarget::Object(id) if blockers.contains(&id) => {
                    assigned.entry(id).or_default().add(amount, deathtouch);
                }
                _ => assigns_past_blockers = true,
            }
        }
        let every_blocker_lethal = blockers
            .iter()
            .all(|blocker| self.has_lethal_assignment(*blocker, &assigned));
        if assigns_past_blockers && !every_blocker_lethal {
            return Err(TRAMPLE_NEEDS_LETHAL_DAMAGE);
        }

        if let Some(combat) = self.combat.as_mut() {
            combat.damage_divisions.insert(attacker, division);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests_other_attackers;
