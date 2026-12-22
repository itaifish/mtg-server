//! The first wave of games: before any game has finished, a game in flight
//! counts as the configured expected rows, so an actor with many slots
//! does not start a game in each of them.

use std::time::{Duration, Instant};

use mtg_bot::throttle::{Consumed, CursorError, LearnerCursor, Throttle, ThrottleSettings};

const LIMIT: u64 = 1_000;
const EXPECTED_GAME_ROWS: u64 = 206;
/// The toy gate runs 32 games in flight per actor.
const SLOTS: usize = 32;
const MEASURED_GAME_ROWS: u64 = 100;
const NO_PRIOR: u64 = 0;

struct NothingRead;

impl LearnerCursor for NothingRead {
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError> {
        Ok(Some(vec![]))
    }
}

fn throttle(expected_game_rows: u64) -> Throttle {
    Throttle::new(
        ThrottleSettings {
            max_unread_rows: LIMIT,
            poll: Duration::ZERO,
            expected_game_rows,
            prior_games: NO_PRIOR,
        },
        Box::new(NothingRead),
    )
}

/// Starts games with no decisions made yet, as the actor fills its slots
/// at the start of a run, until the throttle holds one back.
fn first_wave(throttle: &mut Throttle, now: Instant) -> usize {
    let mut in_flight = vec![];
    while in_flight.len() < SLOTS && throttle.allows(now, 0, &in_flight) {
        in_flight.push(0);
    }
    in_flight.len()
}

#[test]
fn the_first_wave_counts_each_game_as_the_expected_rows() {
    let now = Instant::now();
    let started = first_wave(&mut throttle(EXPECTED_GAME_ROWS), now);
    let fits = usize::try_from(LIMIT / EXPECTED_GAME_ROWS).expect("small");
    assert_eq!(started, fits + 1, "a game starts while the others fit");
    let rows = u64::try_from(started).expect("small") * EXPECTED_GAME_ROWS;
    assert!(
        rows < LIMIT + EXPECTED_GAME_ROWS,
        "the wave passes the limit by less than one game: {rows} rows"
    );
}

#[test]
fn without_a_prior_the_first_wave_fills_every_slot() {
    assert_eq!(first_wave(&mut throttle(NO_PRIOR), Instant::now()), SLOTS);
}

#[test]
fn a_finished_game_replaces_the_prior_with_the_measured_mean() {
    let now = Instant::now();
    let mut throttle = throttle(EXPECTED_GAME_ROWS);
    throttle.finished(MEASURED_GAME_ROWS);
    assert!(throttle.allows(now, 0, &[0, 0]));
    assert_eq!(throttle.take(now).pending_rows, 2 * MEASURED_GAME_ROWS);
}
