use super::*;
use crate::cards::card_by_name;

pub fn two_player_game() -> GameState {
    let mut state = GameState::new(
        "game1",
        "Test Game",
        vec![Player::new("alice", "Alice"), Player::new("bob", "Bob")],
        42,
    );
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state
}

fn new_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let definition = card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone();
    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    id
}

pub fn add_to_hand(state: &mut GameState, name: &str, owner: &str) -> ObjectId {
    let id = new_card(state, owner, name);
    state.player_zones.get_mut(owner).unwrap().hand.insert(id);
    id
}

/// Replaces `owner`'s library with the named cards, so the first name is the
/// first card drawn. Returns the new object ids in the same order.
pub fn stack_library(state: &mut GameState, owner: &str, top_to_bottom: &[&str]) -> Vec<ObjectId> {
    let ids: Vec<ObjectId> = top_to_bottom
        .iter()
        .map(|name| new_card(state, owner, name))
        .collect();
    // The top of the library is the last element.
    state.player_zones.get_mut(owner).unwrap().library = ids.iter().rev().copied().collect();
    ids
}
