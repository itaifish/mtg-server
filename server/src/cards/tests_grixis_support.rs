use super::tests_support::resolve;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::state::GameState;

pub(super) const ARCHON: &str = "Archon of Cruelty";
pub(super) const BEARS: &str = "Grizzly Bears";
pub(super) const MASTODON: &str = "Siege Mastodon";
pub(super) const ELVES: &str = "Llanowar Elves";
pub(super) const FROG: &str = "Psychic Frog";
pub(super) const OCULUS: &str = "Abhorrent Oculus";
pub(super) const STARTING_LIFE: i32 = 20;
const SETTLE_LIMIT: usize = 8;

pub(super) fn settle(state: &mut GameState) {
    for _ in 0..SETTLE_LIMIT {
        if state.stack.is_empty() || state.pending_decision.is_some() {
            return;
        }
        resolve(state);
    }
}

pub(super) fn minus_counters(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].counter_count(&CounterType::minus_one_minus_one())
}
