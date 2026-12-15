use std::collections::{BTreeMap, BTreeSet};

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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Default)]
struct AssignedDamage {
    amount: u32,
    deathtouch: bool,
}

impl AssignedDamage {
    fn add(&mut self, amount: u32, deathtouch: bool) {
        self.amount += amount;
        self.deathtouch |= deathtouch;
    }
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
                self.has_effective_keyword(id, &Keyword::FirstStrike)
                    || self.has_effective_keyword(id, &Keyword::DoubleStrike)
            })
    }

    /// CR 510.2: the turn-based action of the first strike damage step and of
    /// the combat damage step.
    pub(crate) fn deal_combat_damage(&mut self) {
        let Some(combat) = self.combat.clone() else {
            return;
        };
        let is_first_strike_step =
            matches!(self.phase, Phase::Combat(CombatStep::FirstStrikeDamage));

        // CR 510.2: all combat damage is dealt simultaneously, so every
        // creature assigns its damage before any damage is dealt.
        let mut assignments = vec![];
        let mut assigned: BTreeMap<ObjectId, AssignedDamage> = BTreeMap::new();
        let mut trample_attackers = vec![];

        for attacker in &combat.attackers {
            let Some(amount) =
                self.combat_damage_assigned_by(&combat, attacker.object_id, is_first_strike_step)
            else {
                continue;
            };
            let blockers: Vec<ObjectId> = combat
                .blockers
                .iter()
                .filter(|blocker| {
                    blocker.blocking == attacker.object_id
                        && self.battlefield.contains(&blocker.object_id)
                })
                .map(|blocker| blocker.object_id)
                .collect();
            let was_blocked = combat
                .blockers
                .iter()
                .any(|blocker| blocker.blocking == attacker.object_id);
            let trample = self.has_effective_keyword(attacker.object_id, &Keyword::Trample);

            if blockers.is_empty() {
                // CR 702.19d: a blocked creature with trample whose blockers
                // left assigns all its damage to the player or planeswalker.
                if !was_blocked || trample {
                    assignments.push(CombatDamage {
                        source: attacker.object_id,
                        target: self.attacker_damage_target(&attacker.target),
                        amount,
                    });
                }
                continue;
            }

            if trample {
                trample_attackers.push((attacker.clone(), amount, blockers));
            } else {
                // CR 510.1c: without trample, all damage goes to one blocker.
                let target = blockers[0];
                assignments.push(CombatDamage {
                    source: attacker.object_id,
                    target: Some(DamageTarget::Object(target)),
                    amount,
                });
                let deathtouch =
                    self.has_effective_keyword(attacker.object_id, &Keyword::Deathtouch);
                assigned.entry(target).or_default().add(amount, deathtouch);
            }
        }

        // CR 702.19b: trample assigns lethal damage to every blocker, then
        // the excess to the player, planeswalker or battle.
        for (attacker, amount, blockers) in trample_attackers {
            let deathtouch = self.has_effective_keyword(attacker.object_id, &Keyword::Deathtouch);
            let mut remaining = amount;
            let mut all_blockers_lethal = true;
            for blocker in &blockers {
                let needed = self.lethal_damage_needed(*blocker, deathtouch, &assigned);
                let assigned_amount = needed.min(remaining);
                if assigned_amount > 0 {
                    assignments.push(CombatDamage {
                        source: attacker.object_id,
                        target: Some(DamageTarget::Object(*blocker)),
                        amount: assigned_amount,
                    });
                    assigned
                        .entry(*blocker)
                        .or_default()
                        .add(assigned_amount, deathtouch);
                    remaining -= assigned_amount;
                }
                if !self.has_lethal_assignment(*blocker, &assigned) {
                    all_blockers_lethal = false;
                }
            }
            if remaining > 0 && all_blockers_lethal {
                assignments.push(CombatDamage {
                    source: attacker.object_id,
                    target: self.attacker_damage_target(&attacker.target),
                    amount: remaining,
                });
            }
        }

        // CR 510.1d: a blocking creature assigns its combat damage to the
        // creature it is blocking.
        for blocker in &combat.blockers {
            if let Some(amount) =
                self.combat_damage_assigned_by(&combat, blocker.object_id, is_first_strike_step)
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
                let was_dealt = self.can_receive_damage(&target);
                self.deal_damage(source, target, amount, true);
                if is_first_strike_step && was_dealt {
                    if let Some(combat) = self.combat.as_mut() {
                        combat.dealt_first_strike.insert(source);
                    }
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
        let effective = self.effective_card(object_id)?;
        let has_double_strike = effective.has_keyword(&Keyword::DoubleStrike);
        let assigns_this_step = if is_first_strike_step {
            has_double_strike || effective.has_keyword(&Keyword::FirstStrike)
        } else {
            has_double_strike || !combat.dealt_first_strike.contains(&object_id)
        };
        if !assigns_this_step {
            return None;
        }
        u32::try_from(effective.power?)
            .ok()
            .filter(|&power| power > 0)
    }

    /// CR 702.19b: damage still needed to give this blocker lethal damage,
    /// counting damage already marked and assignments made this step.
    fn lethal_damage_needed(
        &self,
        blocker: ObjectId,
        source_has_deathtouch: bool,
        assigned: &BTreeMap<ObjectId, AssignedDamage>,
    ) -> u32 {
        let Some(effective) = self.effective_card(blocker) else {
            return 0;
        };
        let toughness = effective.toughness.unwrap_or(0);
        if toughness <= 0 {
            return 0;
        }
        let already = assigned.get(&blocker);
        let already_amount = already.map_or(0, |assigned| assigned.amount);
        let already_deathtouch = already.is_some_and(|assigned| assigned.deathtouch);
        let marked = self
            .objects
            .get(&blocker)
            .map(|card| card.damage_marked)
            .unwrap_or(0);
        // CR 702.2c: any nonzero deathtouch damage is lethal.
        if already_deathtouch && already_amount > 0 || marked + already_amount >= toughness as u32 {
            return 0;
        }
        if source_has_deathtouch {
            1
        } else {
            toughness as u32 - (marked + already_amount)
        }
    }

    fn has_lethal_assignment(
        &self,
        blocker: ObjectId,
        assigned: &BTreeMap<ObjectId, AssignedDamage>,
    ) -> bool {
        let Some(effective) = self.effective_card(blocker) else {
            return true;
        };
        let toughness = effective.toughness.unwrap_or(0);
        if toughness <= 0 {
            return true;
        }
        let Some(assigned) = assigned.get(&blocker) else {
            return false;
        };
        let marked = self
            .objects
            .get(&blocker)
            .map(|card| card.damage_marked)
            .unwrap_or(0);
        marked + assigned.amount >= toughness as u32 || assigned.deathtouch && assigned.amount > 0
    }

    fn attacker_damage_target(&self, target: &AttackTarget) -> Option<DamageTarget> {
        match target {
            AttackTarget::Player(player_id) => Some(DamageTarget::Player(player_id.clone())),
            AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => self
                .battlefield
                .contains(object_id)
                .then_some(DamageTarget::Object(*object_id)),
        }
    }
}
