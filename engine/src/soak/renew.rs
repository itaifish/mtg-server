use crate::game::card::ObjectId;
use crate::game::state::GameState;

/// CR 400.7: the card in a library or hand becomes a new object under a fresh
/// id, as manifest dread makes it. Returns the new id, or `None` when the card
/// is in no library or hand.
pub fn renew_hidden_object_id(state: &mut GameState, object_id: ObjectId) -> Option<ObjectId> {
    state.renew_hidden_object_id(object_id)
}
