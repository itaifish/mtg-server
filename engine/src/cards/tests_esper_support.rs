use super::tests_support::{definition, BOB};
use crate::game::card::{CardInstance, ObjectId};
use crate::game::state::GameState;

const ALICE_INDEX: usize = 0;
const BOB_INDEX: usize = 1;
const EXILED_CARD: &str = "Island";

pub(super) fn bobs_turn(state: &mut GameState) {
    state.active_player_index = BOB_INDEX;
    state.priority_index = BOB_INDEX;
}

pub(super) fn alice_has_priority(state: &mut GameState) {
    state.priority_index = ALICE_INDEX;
}

pub(super) fn bob_has_priority(state: &mut GameState) {
    state.priority_index = BOB_INDEX;
}

pub(super) fn cards_in_exile(state: &mut GameState, count: usize) -> Vec<ObjectId> {
    (0..count)
        .map(|_| {
            let id = state.new_object_id();
            let mut card = CardInstance::new(id, BOB, definition(EXILED_CARD));
            card.zone_timestamp = state.continuous_effects.take_timestamp();
            state.objects.insert(id, card);
            state.exile.insert(id);
            id
        })
        .collect()
}
