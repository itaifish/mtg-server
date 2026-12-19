use super::{choose_first_player, keep_hand, mulligan};
use crate::deck::loader::{load_deck, DeckEntry};
use crate::game::card::ObjectId;
use crate::game::state::{GameState, GameStatus, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 42;
const LAND_COUNT: u32 = 17;
const CREATURE_COUNT: u32 = 13;
const MULLIGANS: usize = 2;
const CARD_NAMES: [&str; 2] = ["Forest", "Grizzly Bears"];

fn mulligan_phase() -> GameState {
    let mut state = GameState::new(
        "game",
        "Test Game",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    let deck = [
        DeckEntry {
            card_name: CARD_NAMES[0].into(),
            count: LAND_COUNT,
        },
        DeckEntry {
            card_name: CARD_NAMES[1].into(),
            count: CREATURE_COUNT,
        },
    ];
    load_deck(&mut state, ALICE, &deck).unwrap();
    load_deck(&mut state, BOB, &deck).unwrap();
    state.status = GameStatus::ChoosingPlayOrder;
    state.play_order_chooser = Some(ALICE.into());
    choose_first_player(&mut state, ALICE, ALICE).unwrap();
    state
}

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

// CR 103.5: each mulligan and the count of the cards put on the bottom are
// logged, and the hidden cards are not named.
#[test]
fn two_mulligans_and_the_bottomed_cards_are_logged_without_card_names() {
    let mut state = mulligan_phase();
    for _ in 0..MULLIGANS {
        mulligan(&mut state, ALICE).unwrap();
    }
    let bottom: Vec<ObjectId> = state.player_zones[ALICE]
        .hand
        .iter()
        .take(MULLIGANS)
        .copied()
        .collect();

    keep_hand(&mut state, ALICE, &bottom).unwrap();

    let log = log(&state);
    for line in [
        "Alice took a mulligan (1 this game)",
        "Alice took a mulligan (2 this game)",
        "Alice kept a hand of 5 cards and put 2 cards on the bottom of their library",
    ] {
        assert!(
            log.iter().any(|entry| entry == line),
            "{line:?} not in {log:?}"
        );
    }
    assert!(
        log.iter()
            .all(|entry| CARD_NAMES.iter().all(|name| !entry.contains(name))),
        "{log:?}"
    );
}

#[test]
fn a_hand_kept_with_no_mulligan_is_logged() {
    let mut state = mulligan_phase();

    keep_hand(&mut state, BOB, &[]).unwrap();

    assert!(log(&state).contains(&"Bob kept a hand of 7 cards".to_string()));
}
