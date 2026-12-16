use crate::game::card::ObjectId;
use crate::game::event::GameEvent;

use super::GameState;

impl GameState {
    /// CR 701.21a: `player_id` moves a permanent they control from the
    /// battlefield to its owner's graveyard. A player can't sacrifice a
    /// permanent that someone else controls or an object that is not a
    /// permanent, so nothing happens then.
    pub fn sacrifice(&mut self, player_id: &str, object_id: ObjectId) {
        let controls = self.battlefield.contains(&object_id)
            && self
                .objects
                .get(&object_id)
                .is_some_and(|card| card.controller() == player_id);
        if !controls {
            return;
        }
        // The event comes before the move, so a trigger reads the permanent
        // as it last existed on the battlefield.
        self.emit_event(&GameEvent::Sacrificed {
            object_id,
            controller: player_id.into(),
        });
        self.send_to_graveyard(object_id);
    }

    /// CR 701.21a: the controller of the permanent sacrifices it.
    pub fn sacrifice_by_controller(&mut self, object_id: ObjectId) {
        let Some(controller) = self
            .objects
            .get(&object_id)
            .map(|card| card.controller().clone())
        else {
            return;
        };
        self.sacrifice(&controller, object_id);
    }
}
