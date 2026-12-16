use crate::game::card::ObjectId;
use crate::game::zone::ZoneType;

use super::{AttackTarget, AttackerInfo, GameState};

impl GameState {
    /// CR 702.49a, 509.1h: the attacking creatures the player controls that
    /// no creature blocks, once blockers are declared.
    pub fn unblocked_attackers_of(&self, player_id: &str) -> Vec<ObjectId> {
        let Some(combat) = self
            .combat
            .as_ref()
            .filter(|combat| combat.blockers_declared)
        else {
            return vec![];
        };
        combat
            .attackers
            .iter()
            .map(|attacker| attacker.object_id)
            .filter(|attacker| {
                self.battlefield.contains(attacker)
                    && self
                        .objects
                        .get(attacker)
                        .is_some_and(|card| card.controller() == player_id)
                    && !combat
                        .blockers
                        .iter()
                        .any(|blocker| blocker.blocking == *attacker)
            })
            .collect()
    }

    /// CR 702.49a: returns the unblocked attacker to its owner's hand to
    /// pay the ninjutsu cost of `source_id`, and remembers what it attacked
    /// (CR 702.49c).
    pub fn return_attacker_for(&mut self, source_id: ObjectId, attacker_id: ObjectId) {
        let Some(combat) = self.combat.as_mut() else {
            return;
        };
        let Some(position) = combat
            .attackers
            .iter()
            .position(|attacker| attacker.object_id == attacker_id)
        else {
            return;
        };
        let attacker = combat.attackers.remove(position);
        combat.ninjutsu_targets.insert(source_id, attacker.target);
        self.move_object(attacker_id, ZoneType::Hand);
    }

    /// CR 702.49c, 508.4: puts `object_id` into combat attacking what the
    /// creature returned for its ninjutsu cost attacked. Returns false when
    /// there is no such combat.
    pub fn enter_attacking_for_ninjutsu(&mut self, object_id: ObjectId) -> bool {
        let Some(combat) = self.combat.as_mut() else {
            return false;
        };
        let Some(target) = combat.ninjutsu_targets.remove(&object_id) else {
            return false;
        };
        combat.attackers.push(AttackerInfo { object_id, target });
        true
    }

    /// CR 506.4: whether the attack target is still there to be attacked.
    /// CR 506.4c, 400.7: a planeswalker or battle that left the battlefield
    /// during this combat and came back is a new object that is not
    /// attacked.
    pub fn attack_target_exists(&self, target: &AttackTarget) -> bool {
        match target {
            AttackTarget::Player(player_id) => self.living_turn_order.contains(player_id),
            AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => {
                self.battlefield.contains(object_id)
                    && !self
                        .combat
                        .as_ref()
                        .is_some_and(|combat| combat.removed_targets.contains(object_id))
            }
        }
    }
}
