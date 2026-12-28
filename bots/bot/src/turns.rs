//! Game turns and the turns of one seat. The game counts a turn for each
//! player in turn: game turn 5 is the third turn of the seat on the play,
//! and game turn 6 the third turn of the seat on the draw. Neither
//! Experiment 1 deck takes an extra turn, which would shift every later
//! turn.

use mtg_bots_contract::vocab::Seat;

const SEATS_PER_ROUND: u32 = 2;

/// The turn of `seat` that game turn `game_turn` is or follows.
pub fn seat_turn(seat: Seat, game_turn: u32) -> u32 {
    match seat {
        Seat::Play => game_turn.div_ceil(SEATS_PER_ROUND),
        Seat::Draw => game_turn / SEATS_PER_ROUND,
    }
}

/// The game turn of turn `seat_turn` of `seat`, counted from 1.
pub fn game_turn(seat: Seat, seat_turn: u32) -> u32 {
    match seat {
        Seat::Play => (SEATS_PER_ROUND * seat_turn).saturating_sub(1),
        Seat::Draw => SEATS_PER_ROUND * seat_turn,
    }
}
