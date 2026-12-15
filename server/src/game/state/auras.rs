use crate::engine::actions::etb::put_on_battlefield;
use crate::game::card::ObjectId;

use super::GameState;

impl GameState {
    /// CR 702.103e, 303.4f: the Aura enters attached to the creature its
    /// bestow spell targeted.
    pub fn enter_bestowed(&mut self, object_id: ObjectId, target: ObjectId) {
        let Some(attached) = self.object_epoch(target) else {
            return;
        };
        if let Some(card) = self.objects.get_mut(&object_id) {
            card.is_bestowed = true;
        }
        put_on_battlefield(self, object_id, false);
        if let Some(card) = self.objects.get_mut(&object_id) {
            card.attached_to = Some(attached);
        }
    }

    /// CR 704.5m, 702.103f: an Aura that is attached to an illegal object
    /// goes to its owner's graveyard. A permanent with bestow instead
    /// stops being an Aura and stays on the battlefield as a creature.
    pub fn unattach_illegal_auras(&mut self) -> bool {
        let mut changed = false;
        let auras: Vec<ObjectId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|object_id| {
                self.effective_card(*object_id)
                    .is_some_and(|card| card.subtypes.iter().any(|subtype| subtype == AURA))
            })
            .collect();
        for aura in auras {
            let attached = self
                .objects
                .get(&aura)
                .and_then(|card| card.attached_to)
                .filter(|attached| {
                    self.battlefield.contains(&attached.object_id)
                        && self
                            .objects
                            .get(&attached.object_id)
                            .is_some_and(|card| card.zone_timestamp == attached.zone_timestamp)
                })
                .is_some();
            if attached {
                continue;
            }
            let is_bestowed = self.objects.get(&aura).is_some_and(|card| card.is_bestowed);
            if is_bestowed {
                if let Some(card) = self.objects.get_mut(&aura) {
                    card.is_bestowed = false;
                    card.attached_to = None;
                }
                changed = true;
            } else {
                self.send_to_graveyard(aura);
                changed = true;
            }
        }
        changed
    }
}

pub(crate) const AURA: &str = "Aura";
