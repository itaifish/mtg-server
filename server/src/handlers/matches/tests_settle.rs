use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState, PlayOrDraw};
use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::{settle, MatchChange};
use crate::player_tokens::PlayerTokens;
use crate::store::matches::StoredMatch;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";
const RNG_SEED: u64 = 5;

fn stored_match() -> (StoredMatch, Vec<(&'static str, String)>) {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
        FIRST_GAME,
        None,
    );
    state.add_seat(MatchSeat::new(BOB, "Bob", MatchDeck::default()));
    let mut tokens = PlayerTokens::default();
    let issued = [ALICE, BOB]
        .into_iter()
        .map(|player| (player, tokens.issue(player)))
        .collect();
    (StoredMatch::new(state, tokens, Format::Standard), issued)
}

fn finished_first_game() -> GameState {
    let mut game = GameState::new(
        FIRST_GAME,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        RNG_SEED,
    );
    game.players[1].has_lost = true;
    game.status = GameStatus::Finished;
    game
}

#[test]
fn an_unchanged_match_is_not_written() {
    let (mut stored, _) = stored_match();
    let before = stored.state.clone();

    let change = settle(&mut stored, &before, RNG_SEED).unwrap();

    assert!(matches!(change, MatchChange::Unchanged));
}

#[test]
fn a_recorded_result_is_saved() {
    let (mut stored, _) = stored_match();
    let before = stored.state.clone();
    stored.state.record_game(&finished_first_game());

    let change = settle(&mut stored, &before, RNG_SEED).unwrap();

    assert!(matches!(change, MatchChange::Save));
}

#[test]
fn the_last_missing_choice_starts_the_next_game_with_the_same_tokens() {
    let (mut stored, tokens) = stored_match();
    stored.state.record_game(&finished_first_game());
    for player in [ALICE, BOB] {
        stored
            .state
            .submit_deck(player, MatchDeck::default(), Format::Standard)
            .unwrap();
    }
    stored
        .state
        .choose_play_or_draw(BOB, PlayOrDraw::Play)
        .unwrap();
    let before = stored.state.clone();

    let change = settle(&mut stored, &before, RNG_SEED).unwrap();

    let MatchChange::NextGame(game) = change else {
        panic!("the next game starts");
    };
    assert_eq!(stored.state.current_game().game_id, game.state.game_id);
    assert_eq!(
        game.state.starting_turn_order.first().map(String::as_str),
        Some(BOB)
    );
    for (player, token) in tokens {
        assert_eq!(
            game.tokens.player_for(&token).map(String::as_str),
            Some(player)
        );
    }
}
