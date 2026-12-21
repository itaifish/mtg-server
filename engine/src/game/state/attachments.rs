use crate::game::card::ObjectId;
use crate::game::continuous::while_frozen;

use super::GameState;

/// CR 301.5: the subtype that lets an artifact be attached to a creature.
pub const EQUIPMENT_SUBTYPE: &str = "Equipment";

impl GameState {
    /// CR 701.3a: attaches the Equipment `equipment_id` to `target_id`. An
    /// attachment the rules forbid does nothing (CR 301.5b), and attaching
    /// to the creature it already equips does nothing (CR 701.3b).
    pub fn attach(&mut self, equipment_id: ObjectId, target_id: ObjectId) {
        if !self.battlefield.contains(&equipment_id) || !self.can_equip(equipment_id, target_id) {
            return;
        }
        let Some(target) = self.object_epoch(target_id) else {
            return;
        };
        if let Some(equipment) = self.objects.get_mut(&equipment_id) {
            equipment.attached_to = Some(target);
        }
    }

    /// The creature the Equipment is attached to now, if any.
    #[cfg(any(test, feature = "test-support"))]
    pub fn equipped_creature(&self, equipment_id: ObjectId) -> Option<ObjectId> {
        let attached = self.objects.get(&equipment_id)?.attached_to?;
        self.is_at_epoch(&attached).then_some(attached.object_id)
    }

    /// CR 301.5c: an Equipment that is not a creature can equip a creature
    /// on the battlefield other than itself. CR 702.16d: it can't equip a
    /// creature with protection from it.
    fn can_equip(&self, equipment_id: ObjectId, target_id: ObjectId) -> bool {
        let is_equipment = self.effective_card(equipment_id).is_some_and(|card| {
            card.subtypes
                .iter()
                .any(|subtype| subtype == EQUIPMENT_SUBTYPE)
                && !card.is_creature()
        });
        let is_creature = self
            .effective_card(target_id)
            .is_some_and(|card| card.is_creature());
        is_equipment
            && is_creature
            && equipment_id != target_id
            && self.battlefield.contains(&target_id)
            && !self.is_protected_from(target_id, equipment_id)
    }

    /// CR 704.5n, 702.16d: an Equipment attached to an illegal or missing permanent
    /// becomes unattached and stays on the battlefield. Returns whether any
    /// did.
    pub(crate) fn unattach_illegal_equipment(&mut self) -> bool {
        let illegal = while_frozen(self, || self.illegal_equipment());
        for equipment_id in &illegal {
            if let Some(card) = self.objects.get_mut(equipment_id) {
                card.attached_to = None;
            }
        }
        !illegal.is_empty()
    }

    fn illegal_equipment(&self) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|equipment_id| {
                let is_equipment = self.effective_card(*equipment_id).is_some_and(|card| {
                    card.subtypes
                        .iter()
                        .any(|subtype| subtype == EQUIPMENT_SUBTYPE)
                });
                is_equipment
                    && self
                        .objects
                        .get(equipment_id)
                        .and_then(|card| card.attached_to)
                        .is_some_and(|attached| {
                            !self.is_at_epoch(&attached)
                                || !self.can_equip(*equipment_id, attached.object_id)
                        })
            })
            .collect()
    }
}
