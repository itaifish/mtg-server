use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, GameStatus, Player, Timestamp};
use mtg_server_sdk::types::DateTime;

use super::view::match_view;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";
const RNG_SEED: u64 = 3;
const STARTED_MILLIS: u64 = 1_700_000_000_000;
const DEADLINE_MILLIS: u64 = 1_700_000_600_000;
const AFTER_DEADLINE_MILLIS: u64 = DEADLINE_MILLIS + 1;

fn two_seat_match() -> MatchState {
    let seat = |player_id: &str| MatchSeat::new(player_id, player_id, MatchDeck::default());
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        seat(ALICE),
        FIRST_GAME,
        None,
    );
    state.add_seat(seat(BOB));
    state
}

/// The match after Alice won game 1, with the sideboarding limit running.
fn sideboarding_match() -> MatchState {
    let mut state = two_seat_match();
    let mut game = GameState::new(
        FIRST_GAME,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        RNG_SEED,
    );
    game.players[1].has_lost = true;
    game.status = GameStatus::Finished;
    state.record_game(&game);
    state.enforce_sideboarding_limit(
        Timestamp::from_millis(STARTED_MILLIS),
        Timestamp::from_millis(DEADLINE_MILLIS),
    );
    state
}

#[test]
fn the_view_carries_the_deadline_while_sideboarding_runs() {
    let view = match_view(&sideboarding_match(), None).unwrap();

    let expected = DateTime::from_millis(i64::try_from(DEADLINE_MILLIS).unwrap());
    assert_eq!(view.sideboarding_deadline, Some(expected));
}

#[test]
fn a_running_game_has_no_deadline() {
    let view = match_view(&two_seat_match(), None).unwrap();

    assert_eq!(view.sideboarding_deadline, None);
}

#[test]
fn a_match_that_ran_out_of_time_has_no_deadline() {
    let mut state = sideboarding_match();
    state.enforce_sideboarding_limit(
        Timestamp::from_millis(AFTER_DEADLINE_MILLIS),
        Timestamp::from_millis(AFTER_DEADLINE_MILLIS),
    );

    let view = match_view(&state, None).unwrap();

    assert_eq!(view.sideboarding_deadline, None);
    assert_eq!(view.winner_id, None);
}
