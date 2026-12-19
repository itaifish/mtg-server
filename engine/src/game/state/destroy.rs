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

    /// CR 701.19c: destroys a permanent that can't be regenerated, so its
    /// regeneration shields are not applied. Returns whether it went to
    /// the graveyard.
    pub fn destroy_without_regeneration(&mut self, object_id: ObjectId) -> bool {
        if !self.battlefield.contains(&object_id)
            || self.has_effective_keyword(object_id, &Keyword::Indestructible)
        {
            return false;
        }
        self.send_to_graveyard(object_id);
        true
    }

    /// CR 701.19a: the permanent is tapped, the damage marked on it is
    /// removed, and an attacking or blocking creature is removed from combat
    /// (CR 506.4). Its attacker stays blocked (CR 509.1h).
    fn regenerate(&mut self, object_id: ObjectId) {
        if let Some(card) = self.objects.get_mut(&object_id) {
            card.tapped = true;
            card.damage_marked = 0;
            card.damaged_by_deathtouch = false;
        }
        let attacks_or_blocks = self.combat.as_ref().is_some_and(|combat| {
            combat
                .attackers
                .iter()
                .any(|attacker| attacker.object_id == object_id)
                || combat
                    .blockers
                    .iter()
                    .any(|blocker| blocker.object_id == object_id)
        });
        if attacks_or_blocks {
            self.remove_from_combat(object_id);
        }
    }
}
