use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};
use mtg_server_sdk::error::JoinGameError;
use mtg_server_sdk::model::{DeckCardCount, DeckCardName, DecklistEntry};

use super::lobby::seat_joining_player;
use crate::player_tokens::PlayerTokens;
use crate::store::StoredGame;

const TEST_RNG_SEED: u64 = 42;
const MOUNTAINS: i32 = 59;
const BANNED_CARD: &str = "Simian Spirit Guide";

fn entry(card_name: &str, count: i32) -> DecklistEntry {
    DecklistEntry {
        card_name: DeckCardName::try_from(card_name.to_string()).unwrap(),
        count: DeckCardCount::try_from(count).unwrap(),
    }
}

fn game(format: Format) -> StoredGame {
    let state = GameState::new(
        "game",
        "Format test",
        vec![Player::new("alice", "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), format)
}

fn banned_deck() -> Vec<DecklistEntry> {
    vec![entry("Mountain", MOUNTAINS), entry(BANNED_CARD, 1)]
}

#[test]
fn a_modern_game_rejects_a_joiner_with_a_banned_card() {
    let mut game = game(Format::Modern);

    let result = seat_joining_player(&mut game, "Bob", &banned_deck(), None);

    let Err(JoinGameError::ValidationException(error)) = result else {
        panic!("a Modern game must reject the banned card");
    };
    assert_eq!(error.message, format!("{BANNED_CARD} is banned in Modern"));
}

#[test]
fn a_modern_game_accepts_a_joiner_with_a_legal_deck() {
    let mut game = game(Format::Modern);
    let deck = [entry("Mountain", 60)];

    let (_, _) = seat_joining_player(&mut game, "Bob", &deck, None).unwrap();

    assert_eq!(game.state.players.len(), 2);
}

#[test]
fn a_standard_game_uses_standard_rules_for_the_joiner() {
    let mut game = game(Format::Standard);
    let deck = [entry("Lightning Bolt", 5)];

    let (_, _) = seat_joining_player(&mut game, "Bob", &deck, None).unwrap();

    assert_eq!(game.state.players.len(), 2);
}
