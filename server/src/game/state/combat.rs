use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};

use super::GameState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatState {
    /// CR 508
    pub attackers: Vec<AttackerInfo>,
    /// CR 509
    pub blockers: Vec<BlockerInfo>,
    /// CR 509.1: declaring no blockers is legal, so an empty `blockers` list
    /// does not show whether the defending player has declared.
    pub blockers_declared: bool,
    /// CR 510.4: creatures that dealt damage in the first strike damage step.
    pub dealt_first_strike: BTreeSet<ObjectId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttackerInfo {
    pub object_id: ObjectId,
    pub target: AttackTarget,
}

/// CR 508.1b
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AttackTarget {
    Player(PlayerId),
    /// CR 306.6
    Planeswalker(ObjectId),
    /// CR 310.5
    Battle(ObjectId),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockerInfo {
    pub object_id: ObjectId,
    pub blocking: ObjectId,
}

struct CombatDamage {
    source: ObjectId,
    target: Option<DamageTarget>,
    amount: u32,
}

impl GameState {
    /// CR 510.4
    pub(super) fn any_combatant_has_first_strike(&self) -> bool {
        let combat = match &self.combat {
            Some(c) => c,
            None => return false,
        };
        combat
            .attackers
            .iter()
            .map(|a| a.object_id)
            .chain(combat.blockers.iter().map(|b| b.object_id))
            .any(|id| {
                self.objects
                    .get(&id)
                    .map(|c| {
                        c.has_keyword(&Keyword::FirstStrike)
                            || c.has_keyword(&Keyword::DoubleStrike)
                    })
                    .unwrap_or(false)
            })
    }

    /// CR 510.2: the turn-based action of the first strike damage step and of
    /// the combat damage step.
    pub(crate) fn deal_combat_damage(&mut self) {
        let Some(combat) = &self.combat else {
            return;
        };
        let is_first_strike_step =
            matches!(self.phase, Phase::Combat(CombatStep::FirstStrikeDamage));

        // CR 510.2: all combat damage is dealt simultaneously, so every
        // creature assigns its damage before any damage is dealt.
        let mut assignments = vec![];
        for attacker in &combat.attackers {
            if let Some(amount) =
                self.combat_damage_assigned_by(combat, attacker.object_id, is_first_strike_step)
            {
                assignments.push(CombatDamage {
                    source: attacker.object_id,
                    target: self.attacker_damage_target(combat, attacker),
                    amount,
                });
            }
        }
        for blocker in &combat.blockers {
            if let Some(amount) =
                self.combat_damage_assigned_by(combat, blocker.object_id, is_first_strike_step)
            {
                assignments.push(CombatDamage {
                    source: blocker.object_id,
                    target: Some(DamageTarget::Object(blocker.blocking)),
                    amount,
                });
            }
        }

        for CombatDamage {
            source,
            target,
            amount,
        } in assignments
        {
            if let Some(target) = target {
                self.deal_damage(source, target, amount, true);
            }
            if is_first_strike_step {
                if let Some(combat) = self.combat.as_mut() {
                    combat.dealt_first_strike.insert(source);
                }
            }
        }
    }

    /// The combat damage a creature assigns in the current step, if any.
    /// - CR 506.4: a creature that left the battlefield is out of combat.
    /// - CR 510.4: in the first strike damage step, only a creature with
    ///   first strike or double strike assigns damage. In the step after it,
    ///   a creature that dealt damage in the first step assigns damage again
    ///   only if it has double strike.
    /// - CR 510.1a: a creature with power 0 or less assigns no damage.
    fn combat_damage_assigned_by(
        &self,
        combat: &CombatState,
        object_id: ObjectId,
        is_first_strike_step: bool,
    ) -> Option<u32> {
        if !self.battlefield.contains(&object_id) {
            return None;
        }
        let card = self.objects.get(&object_id)?;
        let has_double_strike = card.has_keyword(&Keyword::DoubleStrike);
        let assigns_this_step = if is_first_strike_step {
            has_double_strike || card.has_keyword(&Keyword::FirstStrike)
        } else {
            has_double_strike || !combat.dealt_first_strike.contains(&object_id)
        };
        if !assigns_this_step {
            return None;
        }
        u32::try_from(card.effective_power()?)
            .ok()
            .filter(|&power| power > 0)
    }

    /// - CR 510.1b: an unblocked attacker assigns its damage to what it
    ///   attacks.
    /// - CR 510.1c: a blocked attacker assigns its damage to a creature that
    ///   blocks it. It assigns no damage if every blocker has left the
    ///   battlefield.
    fn attacker_damage_target(
        &self,
        combat: &CombatState,
        attacker: &AttackerInfo,
    ) -> Option<DamageTarget> {
        let mut blockers = combat
            .blockers
            .iter()
            .filter(|b| b.blocking == attacker.object_id)
            .peekable();
        if blockers.peek().is_some() {
            // TODO: damage assignment among several blockers, trample
            return blockers
                .find(|b| self.battlefield.contains(&b.object_id))
                .map(|b| DamageTarget::Object(b.object_id));
        }
        match &attacker.target {
            AttackTarget::Player(player_id) => Some(DamageTarget::Player(player_id.clone())),
            // TODO: damage to planeswalkers and battles
            AttackTarget::Planeswalker(_) | AttackTarget::Battle(_) => None,
        }
    }
}
