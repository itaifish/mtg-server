//! The rematch key while the match row lacks the result of its last game.

use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::rematch::rematch_key;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";
const SECOND_GAME: &str = "game-2";
const RNG_SEED: u64 = 6;

/// A game Alice won.
fn won_by_alice(game_id: &str) -> GameState {
    let mut game = GameState::new(
        game_id,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        RNG_SEED,
    );
    game.status = GameStatus::Finished;
    game.players[1].has_lost = true;
    game
}

#[test]
fn an_earlier_game_reaches_the_key_before_the_row_records_the_last_result() {
    let first = won_by_alice(FIRST_GAME);
    let second = won_by_alice(SECOND_GAME);
    let seat = |player_id: &str| MatchSeat::new(player_id, player_id, MatchDeck::default());
    let mut row = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        seat(ALICE),
        FIRST_GAME,
        None,
    );
    row.add_seat(seat(BOB));
    row.record_game(&first);
    row.begin_game(SECOND_GAME);

    assert_eq!(
        rematch_key(&first, Some((&row, &second))),
        Ok(SECOND_GAME.to_string())
    );
}
