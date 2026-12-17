use super::tests_support::answer;
use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const ALICE_INDEX: usize = 0;
const BOB_INDEX: usize = 1;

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

pub(super) fn zone_of(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

pub(super) fn is_on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}

pub(super) fn is_tapped(state: &GameState, object_id: ObjectId) -> bool {
    state.objects[&object_id].tapped
}

pub(super) fn library(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].library.clone()
}

pub(super) fn yes(state: &mut GameState, player_id: &str) {
    answer_yes_no(state, player_id, true);
}

pub(super) fn no(state: &mut GameState, player_id: &str) {
    answer_yes_no(state, player_id, false);
}

fn answer_yes_no(state: &mut GameState, player_id: &str, reply: bool) {
    let decision = state.pending_decision.as_ref().expect("a decision");
    assert_eq!(decision.kind, DecisionKind::YesNo);
    assert_eq!(decision.player_id, player_id);
    answer(state, player_id, DecisionAnswer::YesNo(reply));
}
