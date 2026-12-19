//! Which engine player sits in which seat, and the deck each plays.

use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::game::state::GameState;
use mtg_engine::soak::{Deck, Matchup};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seats {
    /// Indexed by `Seat::index`: the player on the play, then on the draw.
    ids: [String; 2],
    decks: [Deck; 2],
}

impl Seats {
    /// The seats once the play order is chosen. The first deck of the
    /// matchup is on the play.
    pub(crate) fn new(state: &GameState, matchup: Matchup) -> Option<Self> {
        let play = state.starting_turn_order.first()?.clone();
        let draw = state.starting_turn_order.get(1)?.clone();
        Some(Self {
            ids: [play, draw],
            decks: [matchup.first, matchup.second],
        })
    }

    pub(crate) fn id(&self, seat: Seat) -> &str {
        &self.ids[seat.index()]
    }

    pub(crate) fn deck(&self, seat: Seat) -> Deck {
        self.decks[seat.index()]
    }

    pub(crate) fn seat_of(&self, player_id: &str) -> Option<Seat> {
        Seat::ALL
            .iter()
            .copied()
            .find(|seat| self.id(*seat) == player_id)
    }
}
