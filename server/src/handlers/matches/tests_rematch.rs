use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::rematch::{rematch_key, GAME_NOT_FINISHED, MATCH_CONTINUES};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";
const SECOND_GAME: &str = "game-2";
const RNG_SEED: u64 = 5;

/// A game Alice won, or one still running.
fn game(game_id: &str, status: GameStatus) -> GameState {
    let mut game = GameState::new(
        game_id,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        RNG_SEED,
    );
    game.status = status;
    game.players[1].has_lost = status == GameStatus::Finished;
    game
}

fn new_match(length: MatchLength) -> MatchState {
    let seat = |player_id: &str| MatchSeat::new(player_id, player_id, MatchDeck::default());
    let mut state = MatchState::new("match", "Test", length, seat(ALICE), FIRST_GAME, None);
    state.add_seat(seat(BOB));
    state
}

#[test]
fn a_running_game_has_no_rematch() {
    let running = game(FIRST_GAME, GameStatus::InProgress);

    assert_eq!(rematch_key(&running, None), Err(GAME_NOT_FINISHED));
}

#[test]
fn a_finished_standalone_game_is_its_key() {
    let finished = game(FIRST_GAME, GameStatus::Finished);

    assert_eq!(rematch_key(&finished, None), Ok(FIRST_GAME.to_string()));
}

#[test]
fn a_match_between_games_has_no_rematch() {
    let finished = game(FIRST_GAME, GameStatus::Finished);
    let between_games = new_match(MatchLength::BestOfThree);

    assert_eq!(
        rematch_key(&finished, Some((&between_games, &finished))),
        Err(MATCH_CONTINUES)
    );
}

#[test]
fn a_finished_match_is_keyed_by_its_last_game_before_the_row_records_the_result() {
    let finished = game(FIRST_GAME, GameStatus::Finished);
    let unrecorded = new_match(MatchLength::BestOfOne);

    assert_eq!(
        rematch_key(&finished, Some((&unrecorded, &finished))),
        Ok(FIRST_GAME.to_string())
    );
}

#[test]
fn an_earlier_game_of_a_finished_match_shares_the_key_of_the_last_game() {
    let first = game(FIRST_GAME, GameStatus::Finished);
    let mut state = new_match(MatchLength::BestOfThree);
    let second = game(SECOND_GAME, GameStatus::Finished);
    state.record_game(&first);
    state.begin_game(SECOND_GAME);
    state.record_game(&second);

    assert_eq!(
        rematch_key(&first, Some((&state, &second))),
        Ok(SECOND_GAME.to_string())
    );
}

#[test]
fn an_earlier_game_of_a_running_match_has_no_rematch() {
    let first = game(FIRST_GAME, GameStatus::Finished);
    let mut state = new_match(MatchLength::BestOfThree);
    let second = game(SECOND_GAME, GameStatus::InProgress);
    state.record_game(&first);
    state.begin_game(SECOND_GAME);

    assert_eq!(
        rematch_key(&first, Some((&state, &second))),
        Err(MATCH_CONTINUES)
    );
}
