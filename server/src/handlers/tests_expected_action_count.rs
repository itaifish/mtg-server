use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::GameState;

use super::gameplay::{check_expected_action_count, STALE_STATE_MESSAGE_PREFIX};

const CURRENT_COUNT: u64 = 11;
const STALE_COUNT: i32 = 10;

fn game_at_current_count() -> GameState {
    let mut state = two_player_game();
    state.action_count = CURRENT_COUNT;
    state
}

#[test]
fn missing_expected_count_is_accepted() {
    assert!(check_expected_action_count(&game_at_current_count(), None).is_ok());
}

#[test]
fn matching_expected_count_is_accepted() {
    let state = game_at_current_count();
    assert!(check_expected_action_count(&state, Some(CURRENT_COUNT as i32)).is_ok());
}

#[test]
fn older_expected_count_is_rejected_as_stale() {
    let result = check_expected_action_count(&game_at_current_count(), Some(STALE_COUNT));

    let Err(ActionError::Illegal(message)) = result else {
        panic!("expected an illegal-action error, got {result:?}");
    };
    assert!(message.starts_with(STALE_STATE_MESSAGE_PREFIX));
    assert!(message.contains(&STALE_COUNT.to_string()));
    assert!(message.contains(&CURRENT_COUNT.to_string()));
}

#[test]
fn newer_expected_count_is_rejected_as_stale() {
    let ahead = CURRENT_COUNT as i32 + 1;
    let result = check_expected_action_count(&game_at_current_count(), Some(ahead));
    assert!(
        matches!(result, Err(ActionError::Illegal(message)) if message.starts_with(STALE_STATE_MESSAGE_PREFIX))
    );
}
