use super::{
    choose_first_player, keep_hand, mulligan, reveal_opening_hand_card,
    revealable_opening_hand_cards, ALREADY_REVEALED, NOT_IN_OPENING_HAND, NO_REVEAL_ABILITY,
    REVEAL_TOO_LATE,
};
use crate::deck::loader::{load_deck, DeckEntry};
use crate::engine::actions::tests_support::assert_illegal;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::tests_helper::{add_to_hand, triggers_from};
use crate::game::state::{GameState, GameStatus, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TEST_RNG_SEED: u64 = 42;
const DECK_SIZE: u32 = 30;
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

fn a_forest_in_hand(state: &GameState, player_id: &str) -> ObjectId {
    *state.player_zones[player_id].hand.iter().next().unwrap()
}

#[test]
fn a_kept_card_with_the_ability_is_revealed_before_the_first_turn() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, BOB);
    keep_both(&mut state);

    assert_eq!(revealable_opening_hand_cards(&state, BOB), [devourer]);
    reveal_opening_hand_card(&mut state, BOB, devourer).unwrap();

    assert!(state.opening_hand_revealed.contains(&devourer));
    assert!(revealable_opening_hand_cards(&state, BOB).is_empty());
}

/// CR 103.6: the reveal comes once the mulligan process is complete.
#[test]
fn nothing_is_revealed_while_a_player_still_decides_on_a_mulligan() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, ALICE);

    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, devourer),
        REVEAL_TOO_LATE,
    );
    keep_hand(&mut state, ALICE, &[]).unwrap();
    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, devourer),
        REVEAL_TOO_LATE,
    );
    assert!(revealable_opening_hand_cards(&state, ALICE).is_empty());
    assert!(state.opening_hand_revealed.is_empty());
}

/// CR 103.6b: only a card that says so is revealed from the opening hand.
#[test]
fn a_card_without_the_ability_is_not_revealed() {
    let mut state = mulligan_phase();
    keep_both(&mut state);
    let forest = a_forest_in_hand(&state, ALICE);

    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, forest),
        NO_REVEAL_ABILITY,
    );
    assert!(revealable_opening_hand_cards(&state, ALICE).is_empty());
    assert!(state.opening_hand_revealed.is_empty());
}

/// CR 103.5: the opening hand is the hand the player kept. A card that
/// reaches the hand later is not part of it.
#[test]
fn a_card_put_into_the_hand_after_the_keep_is_not_revealed() {
    let mut state = mulligan_phase();
    keep_both(&mut state);
    let drawn = add_to_hand(&mut state, DEVOURER, BOB);

    assert_illegal(
        reveal_opening_hand_card(&mut state, BOB, drawn),
        NOT_IN_OPENING_HAND,
    );
    assert!(revealable_opening_hand_cards(&state, BOB).is_empty());
}

#[test]
fn a_card_in_the_opponents_opening_hand_is_not_revealed() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, BOB);
    keep_both(&mut state);

    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, devourer),
        NOT_IN_OPENING_HAND,
    );
}

/// CR 103.6: the reveal comes before the first turn, so the player who goes
/// second cannot wait for a later step of the first turn.
#[test]
fn the_opening_hand_is_not_revealed_once_the_first_turn_is_under_way() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, BOB);
    keep_both(&mut state);
    state.advance_phase();
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));

    assert_illegal(
        reveal_opening_hand_card(&mut state, BOB, devourer),
        REVEAL_TOO_LATE,
    );
    assert!(revealable_opening_hand_cards(&state, BOB).is_empty());
}

/// CR 103.6b
#[test]
fn a_card_is_revealed_only_once() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, ALICE);
    keep_both(&mut state);
    reveal_opening_hand_card(&mut state, ALICE, devourer).unwrap();

    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, devourer),
        ALREADY_REVEALED,
    );
}

/// CR 103.5, 103.6b: a hand that is shuffled away was never an opening
/// hand. A game saved with a reveal from such a hand loses the reveal.
#[test]
fn a_mulligan_clears_the_reveals_of_the_hand_that_goes_back() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, ALICE);
    let kept_by_bob = add_to_hand(&mut state, DEVOURER, BOB);
    state.opening_hand_revealed.insert(devourer);
    state.opening_hand_revealed.insert(kept_by_bob);

    mulligan(&mut state, ALICE).unwrap();

    assert!(!state.opening_hand_revealed.contains(&devourer));
    assert!(state.opening_hand_revealed.contains(&kept_by_bob));
}

#[test]
fn a_bottomed_card_is_not_in_the_opening_hand() {
    let mut state = mulligan_phase();
    mulligan(&mut state, ALICE).unwrap();
    let devourer = add_to_hand(&mut state, DEVOURER, ALICE);
    keep_hand(&mut state, ALICE, &[devourer]).unwrap();
    keep_hand(&mut state, BOB, &[]).unwrap();

    let pregame = &state.get_player(ALICE).unwrap().pregame;
    assert!(!pregame.opening_hand.contains(&devourer));
    assert_eq!(pregame.opening_hand, state.player_zones[ALICE].hand);
    assert_illegal(
        reveal_opening_hand_card(&mut state, ALICE, devourer),
        NOT_IN_OPENING_HAND,
    );
}

/// The player who goes second reveals before the first turn and gets the
/// trigger in the first upkeep of the second turn.
#[test]
fn the_second_players_reveal_triggers_in_that_players_first_upkeep() {
    let mut state = mulligan_phase();
    let devourer = add_to_hand(&mut state, DEVOURER, BOB);
    keep_both(&mut state);
    reveal_opening_hand_card(&mut state, BOB, devourer).unwrap();

    state.advance_phase();
    assert_eq!(triggers_from(&state, devourer), 0);
    state.advance_turn();

    assert_eq!(state.active_player().id, BOB);
    assert_eq!(triggers_from(&state, devourer), 1);
}
