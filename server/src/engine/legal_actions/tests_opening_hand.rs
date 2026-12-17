use super::{for_player, LegalAction};
use crate::deck::loader::{load_deck, DeckEntry};
use crate::engine::actions::pregame::{choose_first_player, keep_hand};
use crate::engine::actions::tests_support::{ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::tests_helper::add_to_hand;
use crate::game::state::{GameState, GameStatus, Player};
use crate::store::action::GameAction;

const TEST_RNG_SEED: u64 = 42;
const DECK_SIZE: u32 = 30;
const LEYLINE: &str = "Leyline of the Guildpact";
const DEVOURER: &str = "Devourer of Destiny";
const FOREST: &str = "Forest";

/// Alice goes first. Both players drew a hand of Forests and have not kept.
fn mulligan_phase() -> GameState {
    let mut state = GameState::new(
        "game",
        "Test Game",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    let deck = [DeckEntry {
        card_name: FOREST.into(),
        count: DECK_SIZE,
    }];
    load_deck(&mut state, ALICE, &deck).unwrap();
    load_deck(&mut state, BOB, &deck).unwrap();
    state.status = GameStatus::ChoosingPlayOrder;
    state.play_order_chooser = Some(ALICE.into());
    choose_first_player(&mut state, ALICE, ALICE).unwrap();
    state
}

fn keep_both(state: &mut GameState) {
    keep_hand(state, ALICE, &[]).unwrap();
    keep_hand(state, BOB, &[]).unwrap();
}

fn opening_hand_actions(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    for_player(state, player_id)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::RevealOpeningHand { object_id } => Some(object_id),
            _ => None,
        })
        .collect()
}

// CR 103.6a
#[test]
fn a_leyline_in_the_opening_hand_is_listed_and_the_listed_action_is_accepted() {
    let mut state = mulligan_phase();
    let leyline = add_to_hand(&mut state, LEYLINE, ALICE);
    keep_both(&mut state);

    assert_eq!(opening_hand_actions(&state, ALICE), [leyline]);
    GameAction::RevealOpeningHand { object_id: leyline }
        .apply(&mut state, ALICE)
        .unwrap();

    assert!(state.battlefield.contains(&leyline));
    assert!(opening_hand_actions(&state, ALICE).is_empty());
}

// CR 103.6: the player who does not have priority may take the action too.
#[test]
fn the_player_who_goes_second_is_offered_the_cards_of_their_opening_hand() {
    let mut state = mulligan_phase();
    let leyline = add_to_hand(&mut state, LEYLINE, BOB);
    let devourer = add_to_hand(&mut state, DEVOURER, BOB);
    keep_both(&mut state);

    assert!(!state.has_priority(BOB));
    assert_eq!(opening_hand_actions(&state, BOB), [leyline, devourer]);
    assert!(opening_hand_actions(&state, ALICE).is_empty());
}

// CR 103.6b
#[test]
fn a_revealed_card_is_not_offered_again() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, ALICE);
    keep_both(&mut state);

    GameAction::RevealOpeningHand {
        object_id: devourer,
    }
    .apply(&mut state, ALICE)
    .unwrap();

    assert!(opening_hand_actions(&state, ALICE).is_empty());
}

// CR 103.6: the actions come after every player has kept a hand.
#[test]
fn nothing_is_offered_while_a_player_still_decides_on_a_mulligan() {
    let mut state = mulligan_phase();
    add_to_hand(&mut state, LEYLINE, ALICE);
    keep_hand(&mut state, ALICE, &[]).unwrap();

    assert!(opening_hand_actions(&state, ALICE).is_empty());
}

#[test]
fn nothing_is_offered_once_the_first_turn_has_begun() {
    let mut state = mulligan_phase();
    add_to_hand(&mut state, LEYLINE, ALICE);
    keep_both(&mut state);

    state.phase = Phase::Beginning(BeginningStep::Upkeep);

    assert!(opening_hand_actions(&state, ALICE).is_empty());
}

#[test]
fn a_card_with_no_opening_hand_ability_is_not_offered() {
    let mut state = mulligan_phase();
    keep_both(&mut state);

    assert!(opening_hand_actions(&state, ALICE).is_empty());
}
