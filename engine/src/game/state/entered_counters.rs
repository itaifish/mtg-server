use crate::game::card::ObjectId;
use crate::game::counter::CounterType;

use super::GameState;

const ONE_COUNTER: u32 = 1;

impl GameState {
    /// CR 614.1c: the card an effect put onto the battlefield gets the
    /// counter the effect says it enters with. A card that went elsewhere
    /// gets none.
    pub(crate) fn put_counters_on_entered(&mut self, object_id: ObjectId, counter: CounterType) {
        if self.battlefield.contains(&object_id) {
            self.put_counters(object_id, counter, ONE_COUNTER);
        }
    }
}
