use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::GameState;
use serde_json::{json, Value};

use super::check::{check, Failure, GameRow};

const ALICE: &str = "alice";
const CARD: &str = "Lightning Bolt";
const FIRST_ID: &str = "first_id";
const OWNER: &str = "owner";
const OTHER_OWNER: &str = "bob";

struct Game {
    state: GameState,
    card: ObjectId,
}

/// A game with one card that became a new object, as manifest dread leaves it.
fn renewed_game() -> Game {
    let mut state = two_player_game();
    let card = add_to_hand(&mut state, CARD, ALICE);
    let first = state.new_object_id();
    state
        .objects
        .get_mut(&card)
        .expect("the card exists")
        .first_id = Some(first);
    Game { state, card }
}

fn as_json(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the state serializes")
}

/// The row of `game` with no logged action, so the replay is its starting state.
fn row(game: &Game) -> GameRow {
    let state = as_json(&game.state);
    GameRow {
        starting_state: state.clone(),
        actions: json!([]),
        state,
        logged_actions: 0,
        started_by: None,
        saved_by: None,
    }
}

fn stored_card<'row>(row: &'row mut GameRow, game: &Game) -> &'row mut Value {
    &mut row.state["objects"][game.card.to_string()]
}

#[test]
fn a_stored_card_without_the_first_id_the_replay_sets_matches() {
    let game = renewed_game();
    let mut row = row(&game);
    stored_card(&mut row, &game)
        .as_object_mut()
        .expect("the card is stored as a map")
        .remove(FIRST_ID);

    check(&row).expect("a missing first_id is not a mismatch");
}

#[test]
fn another_change_to_that_card_is_still_a_mismatch() {
    let game = renewed_game();
    let mut row = row(&game);
    let card = stored_card(&mut row, &game);
    card.as_object_mut()
        .expect("the card is stored as a map")
        .remove(FIRST_ID);
    card[OWNER] = json!(OTHER_OWNER);

    let failure = check(&row).expect_err("the owner differs");

    let Failure::Mismatch(difference) = &failure else {
        panic!("expected a mismatch, got {failure}");
    };
    assert!(difference.path.ends_with(OWNER), "{}", difference.path);
}
