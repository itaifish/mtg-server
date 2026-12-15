use mtg_server_sdk::model::DecklistEntry;

use super::lobby::{list_page, load_decklist};
use crate::game::state::{GameState, Player};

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
        card_name: card_name.into(),
        count,
    }
}

#[test]
fn decklist_fills_the_library() {
    let mut state = lobby();

    let result = load_decklist(&mut state, ALICE, &[entry("Forest", LAND_COUNT)]);

    assert!(result.is_ok());
    assert_eq!(state.player_zones[ALICE].library.len(), 17);
}

#[test]
fn unknown_card_is_reported_to_the_client() {
    let mut state = lobby();

    let result = load_decklist(&mut state, ALICE, &[entry("Nonexistent Card", 1)]);

    let message = result.expect_err("unknown card is an error").0;
    assert!(message.contains("Nonexistent Card"), "{message}");
}

#[test]
fn negative_count_creates_no_cards() {
    let mut state = lobby();

    let result = load_decklist(&mut state, ALICE, &[entry("Forest", -1)]);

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
