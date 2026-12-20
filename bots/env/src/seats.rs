//! Which engine player sits in which seat.

use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::game::state::GameState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seats {
    /// Indexed by `Seat::index`: the player on the play, then on the draw.
    ids: [String; 2],
}

impl Seats {
    /// The seats once the play order is chosen.
    pub(crate) fn new(state: &GameState) -> Option<Self> {
        let play = state.starting_turn_order.first()?.clone();
        let draw = state.starting_turn_order.get(1)?.clone();
        Some(Self { ids: [play, draw] })
    }

    pub(crate) fn id(&self, seat: Seat) -> &str {
        &self.ids[seat.index()]
    }

    pub(crate) fn seat_of(&self, player_id: &str) -> Option<Seat> {
        Seat::ALL
            .iter()
            .copied()
            .find(|seat| self.id(*seat) == player_id)
    }
}
