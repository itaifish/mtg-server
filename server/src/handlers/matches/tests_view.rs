use mtg_engine::game::match_state::{DeckCard, MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::view::match_view;
use mtg_server_sdk::model as api;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FIRST_GAME: &str = "game-1";
const RNG_SEED: u64 = 3;
const FOREST: &str = "Forest";
const FOREST_COUNT: u32 = 20;

fn forest_deck() -> MatchDeck {
    MatchDeck {
        main: vec![DeckCard {
            card_name: FOREST.into(),
            count: FOREST_COUNT,
        }],
        sideboard: vec![],
    }
}

fn match_after_game_one() -> MatchState {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", forest_deck()),
        FIRST_GAME,
        None,
    );
    state.add_seat(MatchSeat::new(BOB, "Bob", forest_deck()));
    let mut game = GameState::new(
        FIRST_GAME,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        RNG_SEED,
    );
    game.players[1].has_lost = true;
    game.status = GameStatus::Finished;
    state.record_game(&game);
    state
}

#[test]
fn a_spectator_sees_the_score_and_no_deck() {
    let view = match_view(&match_after_game_one(), None).unwrap();

    assert_eq!(view.status, api::MatchStatus::Sideboarding);
    assert_eq!(view.your_deck, None);
    let wins: Vec<(String, i32)> = view
        .players
        .iter()
        .map(|player| (player.player_id.clone(), player.wins))
        .collect();
    assert_eq!(wins, vec![(ALICE.into(), 1), (BOB.into(), 0)]);
    assert_eq!(view.games[0].winner_id.as_deref(), Some(ALICE));
    assert_eq!(view.play_order_chooser.as_deref(), Some(BOB));
}

#[test]
fn a_player_sees_only_that_players_deck() {
    let view = match_view(&match_after_game_one(), Some(BOB)).unwrap();

    let deck = view.your_deck.expect("the player's deck");
    assert_eq!(deck.decklist.inner().len(), 1);
    assert_eq!(deck.decklist.inner()[0].card_name.as_str(), FOREST);
}

#[test]
fn no_chooser_is_shown_while_a_game_runs() {
    let state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", forest_deck()),
        FIRST_GAME,
        None,
    );

    let view = match_view(&state, None).unwrap();

    assert_eq!(view.status, api::MatchStatus::InGame);
    assert_eq!(view.play_order_chooser, None);
    assert_eq!(view.current_game_id, FIRST_GAME);
}
