use super::{choose_first_player, keep_hand, mulligan};
use crate::deck::loader::{load_deck, DeckEntry};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::state::{GameState, GameStatus, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const TEST_RNG_SEED: u64 = 42;
const LAND_COUNT: u32 = 17;
const CREATURE_COUNT: u32 = 13;
const OPENING_HAND_SIZE: usize = 7;

/// A game in the mulligan phase with opening hands drawn.
fn mulligan_phase() -> GameState {
    let mut state = GameState::new(
        "game",
        "Test Game",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    let deck = [
        DeckEntry {
            card_name: "Forest".into(),
            count: LAND_COUNT,
        },
        DeckEntry {
            card_name: "Grizzly Bears".into(),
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

fn hand_of(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state.player_zones[player_id].hand.iter().copied().collect()
}

#[test]
fn bottomed_cards_go_under_the_library() {
    let mut state = mulligan_phase();
    mulligan(&mut state, ALICE).unwrap();
    let bottomed = hand_of(&state, ALICE)[0];

    keep_hand(&mut state, ALICE, &[bottomed]).unwrap();

    let zones = &state.player_zones[ALICE];
    assert_eq!(zones.library.first(), Some(&bottomed));
    assert!(!zones.hand.contains(&bottomed));
    assert_eq!(zones.hand.len(), OPENING_HAND_SIZE - 1);
}

#[test]
fn the_same_card_cannot_be_bottomed_twice() {
    let mut state = mulligan_phase();
    mulligan(&mut state, ALICE).unwrap();
    mulligan(&mut state, ALICE).unwrap();
    let card = hand_of(&state, ALICE)[0];
    let library_size = state.player_zones[ALICE].library.len();

    let result = keep_hand(&mut state, ALICE, &[card, card]);

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    let zones = &state.player_zones[ALICE];
    assert_eq!(zones.hand.len(), OPENING_HAND_SIZE);
    assert_eq!(zones.library.len(), library_size);
    assert!(!state.get_player(ALICE).unwrap().pregame.has_kept);
}

#[test]
fn a_card_from_another_hand_cannot_be_bottomed() {
    let mut state = mulligan_phase();
    mulligan(&mut state, ALICE).unwrap();
    let bobs_card = hand_of(&state, BOB)[0];

    let result = keep_hand(&mut state, ALICE, &[bobs_card]);

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert!(state.player_zones[BOB].hand.contains(&bobs_card));
}

#[test]
fn unknown_player_cannot_keep_or_mulligan() {
    let mut state = mulligan_phase();

    assert!(matches!(
        keep_hand(&mut state, UNKNOWN_PLAYER, &[]),
        Err(ActionError::PlayerNotFound(_))
    ));
    assert!(matches!(
        mulligan(&mut state, UNKNOWN_PLAYER),
        Err(ActionError::PlayerNotFound(_))
    ));
}

#[test]
fn a_player_who_kept_cannot_mulligan() {
    let mut state = mulligan_phase();
    keep_hand(&mut state, ALICE, &[]).unwrap();

    let result = mulligan(&mut state, ALICE);

    assert!(matches!(result, Err(ActionError::Illegal(_))));
    assert_eq!(state.get_player(ALICE).unwrap().pregame.mulligan_count, 0);
}
