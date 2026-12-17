use crate::game::card::{CardInstance, ObjectId};
use crate::game::effect::allosaurus::FACE_DOWN_NAME;
use crate::game::zone::ZoneType;

use super::GameState;

impl GameState {
    /// CR 400.7: the card in a library or hand becomes a new object under a
    /// fresh id, at the position it holds in that zone. Returns the new id,
    /// or `None` when the card is in no library or hand.
    pub(crate) fn renew_hidden_object_id(&mut self, object_id: ObjectId) -> Option<ObjectId> {
        let (zone @ (ZoneType::Library | ZoneType::Hand), Some(player_id)) =
            self.find_zone(object_id)?
        else {
            return None;
        };
        let player_id = player_id.clone();
        let mut card = self.objects.remove(&object_id)?;
        let renewed = self.new_object_id();
        card.id = renewed;
        self.objects.insert(renewed, card);
        let zones = self.player_zones.get_mut(&player_id)?;
        if zone == ZoneType::Library {
            for id in zones.library.iter_mut().filter(|id| **id == object_id) {
                *id = renewed;
            }
        } else {
            zones.hand.remove(&object_id);
            zones.hand.insert(renewed);
            self.opening_hand_revealed.remove(&object_id);
        }
        Some(renewed)
    }
}

/// CR 708.2: a face-down permanent is a nameless copy that keeps the card
/// it is in `copied_card`.
pub(crate) fn is_face_down(card: &CardInstance) -> bool {
    card.copied_card.is_some() && card.definition.name == FACE_DOWN_NAME
}
