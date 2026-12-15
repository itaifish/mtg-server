use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;

use super::GameState;

impl GameState {
    /// CR 701.8a: destroys a permanent. Returns whether it went to the
    /// graveyard.
    /// - CR 702.12b: a permanent with indestructible is not destroyed.
    /// - CR 701.19a: a regeneration shield replaces the destruction.
    pub fn destroy(&mut self, object_id: ObjectId) -> bool {
        if !self.battlefield.contains(&object_id)
            || self.has_effective_keyword(object_id, &Keyword::Indestructible)
        {
            return false;
        }
        if self.use_regeneration_shield(object_id) {
            self.regenerate(object_id);
            return false;
        }
        self.send_to_graveyard(object_id);
        true
    }

    /// CR 701.19a: the permanent is tapped, the damage marked on it is
    /// removed, and it is removed from combat (CR 506.4).
    fn regenerate(&mut self, object_id: ObjectId) {
        if let Some(card) = self.objects.get_mut(&object_id) {
            card.tapped = true;
            card.damage_marked = 0;
            card.damaged_by_deathtouch = false;
        }
        if let Some(combat) = self.combat.as_mut() {
            combat
                .attackers
                .retain(|attacker| attacker.object_id != object_id);
            combat
                .blockers
                .retain(|blocker| blocker.object_id != object_id && blocker.blocking != object_id);
        }
    }
}
