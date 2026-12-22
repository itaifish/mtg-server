//! The first game to end is a short one. Its rows must not let the actor
//! fill every slot, or the games in flight end far past the limit.

use std::time::{Duration, Instant};

use mtg_bot::throttle::{Consumed, CursorError, LearnerCursor, Throttle, ThrottleSettings};

/// Experiment 1 Step 4: 2 update batches of 131,072 rows across 32 actors.
const LIMIT: u64 = 8_192;
const EXPECTED_GAME_ROWS: u64 = 206;
const SLOTS: usize = 128;
const SHORT_GAME_ROWS: u64 = 40;
const TYPICAL_GAME_ROWS: u64 = 200;

struct NothingRead;

impl LearnerCursor for NothingRead {
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError> {
        Ok(Some(vec![]))
    }
}

fn throttle(prior_games: u64) -> Throttle {
    Throttle::new(
        ThrottleSettings {
            max_unread_rows: LIMIT,
            poll: Duration::ZERO,
            expected_game_rows: EXPECTED_GAME_ROWS,
            prior_games,
        },
        Box::new(NothingRead),
    )
}

/// The rows the actor holds once every game it started ends with
/// `TYPICAL_GAME_ROWS`, after a first wave and one short game.
fn rows_after_a_short_first_game(throttle: &mut Throttle) -> u64 {
    let now = Instant::now();
    let mut in_flight: Vec<u64> = vec![];
    while in_flight.len() < SLOTS && throttle.allows(now, 0, &in_flight) {
        in_flight.push(0);
    }
    in_flight.pop();
    throttle.finished(SHORT_GAME_ROWS);
    let open_rows = SHORT_GAME_ROWS;
    while in_flight.len() < SLOTS && throttle.allows(now, open_rows, &in_flight) {
        in_flight.push(0);
    }
    open_rows + u64::try_from(in_flight.len()).expect("small") * TYPICAL_GAME_ROWS
}

#[test]
fn a_short_first_game_does_not_let_the_actor_fill_every_slot() {
    let rows = rows_after_a_short_first_game(&mut throttle(SLOTS as u64));
    assert!(
        rows <= LIMIT + EXPECTED_GAME_ROWS,
        "{rows} rows against a limit of {LIMIT}"
    );
}

#[test]
fn without_prior_games_one_short_game_overshoots_the_limit_threefold() {
    let rows = rows_after_a_short_first_game(&mut throttle(0));
    assert!(rows > 3 * LIMIT, "{rows} rows");
}
