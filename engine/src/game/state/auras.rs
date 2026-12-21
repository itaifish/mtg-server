use crate::engine::actions::etb::put_on_battlefield;
use crate::game::card::ObjectId;
use crate::game::continuous::while_frozen;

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
        let illegal = while_frozen(self, || self.illegal_auras());
        for aura in &illegal {
            let is_bestowed = self.objects.get(aura).is_some_and(|card| card.is_bestowed);
            if is_bestowed {
                if let Some(card) = self.objects.get_mut(aura) {
                    card.is_bestowed = false;
                    card.attached_to = None;
                }
            } else {
                self.send_to_graveyard(*aura);
            }
        }
        !illegal.is_empty()
    }

    fn illegal_auras(&self) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|object_id| {
                self.effective_card(*object_id)
                    .is_some_and(|card| card.subtypes.iter().any(|subtype| subtype == AURA))
                    && !self.aura_attachment_is_legal(*object_id)
            })
            .collect()
    }

    /// Whether the Aura is attached to an object that its enchant ability
    /// allows.
    /// - CR 303.4c: the object is the same object on the battlefield, and
    ///   a bestowed Aura (enchant creature, CR 702.103a) needs a creature.
    /// - CR 303.4d: an Aura can't enchant itself.
    /// - CR 702.16c: the object has no protection from the Aura.
    fn aura_attachment_is_legal(&self, aura: ObjectId) -> bool {
        let Some(attached) = self.objects.get(&aura).and_then(|card| card.attached_to) else {
            return false;
        };
        let enchanted = attached.object_id;
        let enchants_creature = self.objects.get(&aura).is_some_and(|card| card.is_bestowed);
        self.is_at_epoch(&attached)
            && enchanted != aura
            && (!enchants_creature
                || self
                    .effective_card(enchanted)
                    .is_some_and(|card| card.is_creature()))
            && !self.is_protected_from(enchanted, aura)
    }
}

pub(crate) const AURA: &str = "Aura";
