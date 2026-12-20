//! The frozen preset decks as explicit seat lists.

use mtg_engine::soak::{Matchup, SeatList};

/// Both lists of a preset matchup, the first deck on the play.
pub fn preset_lists(matchup: Matchup) -> [SeatList; 2] {
    [matchup.first.seat_list(), matchup.second.seat_list()]
}
