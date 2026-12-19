use super::tests_support::resolve;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::state::GameState;

pub const ARCHON: &str = "Archon of Cruelty";
pub const BEARS: &str = "Grizzly Bears";
pub const MASTODON: &str = "Siege Mastodon";
pub const ELVES: &str = "Llanowar Elves";
pub const FROG: &str = "Psychic Frog";
pub const OCULUS: &str = "Abhorrent Oculus";
pub const STARTING_LIFE: i32 = 20;
const SETTLE_LIMIT: usize = 8;

pub fn settle(state: &mut GameState) {
    for _ in 0..SETTLE_LIMIT {
        if state.stack.is_empty() || state.pending_decision.is_some() {
            return;
        }
        resolve(state);
    }
}

pub fn minus_counters(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].counter_count(&CounterType::minus_one_minus_one())
}
