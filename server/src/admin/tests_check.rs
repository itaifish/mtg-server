use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::game::state::{AutoPassMode, GameState, Player};
use serde_json::{json, Value};

use super::check::{check, guarded, Failure, GameRow, ACTION_LOG, STARTING_STATE, STATE};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const SEED: u64 = 5;
pub(super) const TURN_FIELD: &str = "turn_number";
pub(super) const CHANGED_TURN: u32 = 99;
const PANIC_MESSAGE: &str = "the engine broke";
/// A row saved before definitions were stored by name.
const EMBEDDED_ROW: &str = include_str!("../store/fixtures/embedded_definitions.json");

type Part = fn(&mut GameRow) -> &mut Value;

fn starting_state() -> GameState {
    GameState::new(
        "check".to_string(),
        "check",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        SEED,
    )
}

pub(super) fn played_actions() -> Vec<LoggedAction> {
    vec![
        LoggedAction::new(
            ALICE,
            GameAction::SetAutoPass {
                mode: AutoPassMode::default(),
            },
        ),
        LoggedAction::new(BOB, GameAction::Concede),
    ]
}

fn as_json(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the state serializes")
}

/// The row the server holds after it applied `actions` to the start.
pub(super) fn row_after(actions: &[LoggedAction]) -> GameRow {
    let mut state = starting_state();
    for action in actions {
        action.apply(&mut state).expect("the engine accepts it");
    }
    GameRow {
        starting_state: as_json(&starting_state()),
        actions: serde_json::to_value(actions).expect("the actions serialize"),
        state: as_json(&state),
        logged_actions: i64::try_from(actions.len()).expect("a short log"),
        started_by: None,
        saved_by: None,
    }
}

#[test]
fn a_row_whose_log_replays_to_its_state_matches() {
    for actions in [vec![], played_actions()] {
        check(&row_after(&actions)).expect("the row matches");
    }
}

#[test]
fn a_changed_stored_state_is_a_mismatch_at_the_changed_field() {
    let mut row = row_after(&played_actions());
    let replayed_turn = row.state[TURN_FIELD].clone();
    row.state[TURN_FIELD] = json!(CHANGED_TURN);

    let failure = check(&row).expect_err("the states differ");

    let Failure::Mismatch(difference) = &failure else {
        panic!("expected a mismatch, got {failure}");
    };
    assert_eq!(difference.path, TURN_FIELD);
    assert_eq!(difference.replayed, Some(replayed_turn));
    assert_eq!(difference.stored, Some(json!(CHANGED_TURN)));
    assert!(failure.to_string().contains(TURN_FIELD), "{failure}");
}

#[test]
fn a_log_shorter_than_the_row_counts_is_incomplete() {
    let mut row = row_after(&played_actions());
    row.actions
        .as_array_mut()
        .expect("the actions are an array")
        .pop();

    let failure = check(&row).expect_err("an action is missing");

    assert!(
        matches!(
            failure,
            Failure::Incomplete {
                logged: 2,
                found: 1
            }
        ),
        "{failure}"
    );
}

#[test]
fn an_action_the_engine_refuses_names_its_place_in_the_log() {
    let mut row = row_after(&played_actions());
    let stranger = LoggedAction::new(UNKNOWN_PLAYER, GameAction::Concede);
    row.actions[0] = serde_json::to_value(&stranger).expect("the action serializes");

    let failure = check(&row).expect_err("carol is not seated");

    let Failure::Refused(error) = &failure else {
        panic!("expected a refusal, got {failure}");
    };
    assert_eq!(error.sequence, 0);
}

#[test]
fn a_part_that_does_not_load_is_named() {
    let unreadable = json!({"not": "a game"});
    let parts: [(&str, Part); 3] = [
        (STARTING_STATE, |row| &mut row.starting_state),
        (ACTION_LOG, |row| &mut row.actions),
        (STATE, |row| &mut row.state),
    ];
    for (name, part) in parts {
        let mut row = row_after(&played_actions());
        *part(&mut row) = unreadable.clone();

        let failure = check(&row).expect_err("the part does not load");

        assert!(
            matches!(failure, Failure::Unreadable { part, .. } if part == name),
            "{name}: {failure}"
        );
    }
}

#[test]
fn a_row_with_embedded_definitions_matches_the_same_game_stored_by_name() {
    let embedded: Value = serde_json::from_str(EMBEDDED_ROW).expect("the fixture is JSON");
    let loaded: GameState = serde_json::from_value(embedded.clone()).expect("the row loads");
    let by_name = as_json(&loaded);
    assert_ne!(by_name, embedded);

    for (starting_state, state) in [
        (embedded.clone(), by_name.clone()),
        (by_name, embedded.clone()),
    ] {
        let row = GameRow {
            starting_state,
            actions: json!([]),
            state,
            logged_actions: 0,
            started_by: None,
            saved_by: None,
        };
        check(&row).expect("both shapes hold the same game");
    }
}

#[test]
fn a_panic_in_a_check_is_a_failure_of_that_game() {
    let failure = guarded(|| panic!("{PANIC_MESSAGE}")).expect_err("the check panicked");

    assert!(
        matches!(&failure, Failure::Panicked(message) if message == PANIC_MESSAGE),
        "{failure}"
    );
    guarded(|| Ok(())).expect("a check that returns is passed through");
}
