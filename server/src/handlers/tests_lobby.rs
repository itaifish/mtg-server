use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};
use mtg_server_sdk::model::{DeckCardCount, DeckCardName, DecklistEntry};

use super::lobby::{list_page, load_decklist};

const ALICE: &str = "alice";
const TEST_RNG_SEED: u64 = 42;
const LAND_COUNT: i32 = 17;

fn lobby() -> GameState {
    GameState::new(
        "game",
        "Test Game",
        vec![Player::new(ALICE, "Alice")],
        TEST_RNG_SEED,
    )
}

fn entry(card_name: &str, count: i32) -> DecklistEntry {
    DecklistEntry {
        card_name: DeckCardName::try_from(card_name.to_string()).unwrap(),
        count: DeckCardCount::try_from(count).unwrap(),
    }
}

#[test]
fn decklist_fills_the_library() {
    let mut state = lobby();

    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Forest", LAND_COUNT)],
        None,
    );

    assert!(result.is_ok());
    assert_eq!(state.player_zones[ALICE].library.len(), 17);
}

#[test]
fn unknown_card_is_reported_to_the_client() {
    let mut state = lobby();

    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Nonexistent Card", 1)],
        None,
    );

    let message = result.expect_err("unknown card is an error").0;
    assert!(message.contains("Nonexistent Card"), "{message}");
}

#[test]
fn an_invalid_sideboard_loads_no_cards_at_all() {
    let mut state = lobby();

    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Forest", LAND_COUNT)],
        Some(&[entry("Forest", 16)]),
    );

    assert!(result.is_err());
    assert!(state.objects.is_empty());
}

#[test]
fn list_page_uses_defaults_when_nothing_is_given() {
    assert_eq!(list_page(None, None), (20, 0));
}

#[test]
fn list_page_keeps_values_inside_the_allowed_range() {
    assert_eq!(list_page(Some(50), Some(40)), (50, 40));
}

#[test]
fn list_page_moves_values_outside_the_range_to_the_nearest_allowed_value() {
    assert_eq!(list_page(Some(0), Some(-5)), (1, 0));
    assert_eq!(list_page(Some(-3), None), (1, 0));
    assert_eq!(
        list_page(Some(i32::MAX), Some(i32::MAX)),
        (100, i64::from(i32::MAX))
    );
}

#[test]
fn sideboard_cards_are_loaded_outside_the_library() {
    let mut state = lobby();
    let sideboard = [
        entry("Walking Ballista", 1),
        entry("Disruptor Flute", 4),
        entry("The Filigree Sylex", 1),
        entry("Extinguisher Battleship", 1),
        entry("Grafdigger's Cage", 1),
        entry("Sundering Titan", 1),
        entry("Liquimetal Coating", 1),
        entry("Ensnaring Bridge", 1),
        entry("The Stone Brain", 1),
        entry("Tormod's Crypt", 1),
        entry("Torpor Orb", 1),
        entry("Trinisphere", 1),
    ];

    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Forest", LAND_COUNT)],
        Some(&sideboard),
    );

    assert!(result.is_ok());
    assert_eq!(state.player_zones[ALICE].library.len(), 17);
    assert_eq!(state.player_zones[ALICE].sideboard.len(), 15);
}

#[test]
fn an_oversized_sideboard_is_rejected_before_it_loads() {
    let mut state = lobby();
    let result = load_decklist(
        &mut state,
        ALICE,
        Format::Standard,
        &[entry("Forest", LAND_COUNT)],
        Some(&[entry("Forest", 16)]),
    );

    assert!(result.is_err());
}
