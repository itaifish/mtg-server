use serde_json::json;

use super::action::{GameAction, LoggedAction};
use super::replay::{has_started, replay, GameLog};
use crate::engine::actions::ActionError;
use crate::game::state::{DecisionAnswer, GameState, GameStatus, Player};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const SEED: u64 = 3;

fn two_player_state() -> GameState {
    GameState::new(
        "replay".to_string(),
        "replay",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        SEED,
    )
}

fn as_json(state: &GameState) -> serde_json::Value {
    serde_json::to_value(state).expect("the state serializes")
}

#[test]
fn only_a_game_past_the_pregame_starts_the_log() {
    let started = [
        (GameStatus::WaitingForPlayers, false),
        (GameStatus::ChoosingPlayOrder, false),
        (GameStatus::ResolvingMulligans, false),
        (GameStatus::InProgress, true),
        (GameStatus::Finished, true),
    ];
    for (status, expected) in started {
        assert_eq!(has_started(status), expected, "{status:?}");
    }
}

#[test]
fn an_empty_log_replays_to_the_starting_state() {
    let state = two_player_state();
    let log = GameLog {
        starting_state: state.clone(),
        actions: vec![],
    };

    let rebuilt = replay(&log).expect("nothing to refuse");

    assert_eq!(as_json(&rebuilt), as_json(&state));
}

#[test]
fn replay_applies_each_action_through_the_engine() {
    let mut expected = two_player_state();
    let concede = LoggedAction::new(BOB, GameAction::Concede);
    concede.apply(&mut expected).expect("bob may concede");
    let log = GameLog {
        starting_state: two_player_state(),
        actions: vec![concede],
    };

    let rebuilt = replay(&log).expect("the concession replays");

    assert_eq!(as_json(&rebuilt), as_json(&expected));
    assert!(rebuilt.get_player(BOB).is_some_and(|bob| bob.has_lost));
}

#[test]
fn replay_names_the_action_the_engine_refused() {
    let log = GameLog {
        starting_state: two_player_state(),
        actions: vec![
            LoggedAction::new(
                ALICE,
                GameAction::SetAutoPass {
                    mode: Default::default(),
                },
            ),
            LoggedAction::new(UNKNOWN_PLAYER, GameAction::Concede),
        ],
    };

    let error = replay(&log).expect_err("carol is not seated");

    assert_eq!(error.sequence, 1);
    assert!(matches!(error.source, ActionError::PlayerNotFound(_)));
}

#[test]
fn a_logged_action_round_trips_through_json() {
    let action = LoggedAction::new(
        ALICE,
        GameAction::MakeChoice {
            answer: DecisionAnswer::YesNo(true),
        },
    );

    let stored = serde_json::to_value(&action).expect("serializes");
    let read: LoggedAction = serde_json::from_value(stored.clone()).expect("deserializes");

    assert_eq!(stored["playerId"], json!(ALICE));
    assert_eq!(stored["action"]["type"], json!("makeChoice"));
    assert_eq!(serde_json::to_value(&read).expect("serializes"), stored);
}
