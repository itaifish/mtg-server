use mtg_engine::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD};
use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};
use mtg_server_sdk::model::{DeckCardCount, DeckCardName, DecklistEntry};

use super::lobby::load_decklist;

const ALICE: &str = "alice";
const TEST_RNG_SEED: u64 = 42;

fn lobby() -> GameState {
    GameState::new(
        "game",
        "Test Game",
        vec![Player::new(ALICE, "Alice")],
        TEST_RNG_SEED,
    )
}

fn entry(card_name: &str, count: u32) -> DecklistEntry {
    DecklistEntry {
        card_name: DeckCardName::try_from(card_name.to_string()).unwrap(),
        count: DeckCardCount::try_from(i32::try_from(count).unwrap()).unwrap(),
    }
}

fn decklist(deck: &[(&str, u32)]) -> Vec<DecklistEntry> {
    deck.iter()
        .map(|(name, count)| entry(name, *count))
        .collect()
}

#[test]
fn modern_presets_load() {
    let presets = [
        (decklist(&BOROS_MAIN), decklist(&BOROS_SIDEBOARD)),
        (decklist(&TRON_MAIN), decklist(&TRON_SIDEBOARD)),
    ];

    for (main, sideboard) in presets {
        let mut state = lobby();

        let result = load_decklist(&mut state, ALICE, Format::Modern, &main, Some(&sideboard));

        assert!(result.is_ok(), "{:?}", result.err().map(|error| error.0));
        assert_eq!(state.player_zones[ALICE].library.len(), 60);
        assert_eq!(state.player_zones[ALICE].sideboard.len(), 15);
    }
}

#[test]
fn modern_rejections_name_the_card_and_load_nothing() {
    let cases = [
        (vec![entry("Mountain", 59)], "59"),
        (
            vec![entry("Mountain", 55), entry("Lightning Bolt", 5)],
            "Lightning Bolt",
        ),
        (
            vec![entry("Mountain", 59), entry("Simian Spirit Guide", 1)],
            "Simian Spirit Guide is banned in Modern",
        ),
        (
            vec![entry("Mountain", 59), entry("Black Lotus", 1)],
            "Black Lotus",
        ),
    ];

    for (main, expected) in cases {
        let mut state = lobby();

        let message = load_decklist(&mut state, ALICE, Format::Modern, &main, None)
            .expect_err("deck breaks a Modern rule")
            .0;

        assert!(message.contains(expected), "{message}");
        assert!(state.objects.is_empty());
    }
}

#[test]
fn standard_games_keep_accepting_small_test_decks() {
    let mut state = lobby();

    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Mountain", 10), entry("Lightning Bolt", 5)],
        None,
    );

    assert!(result.is_ok());
}
