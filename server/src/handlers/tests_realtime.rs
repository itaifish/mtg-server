use mtg_engine::action::{GameAction, LoggedAction, TimedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::{GameClock, GameState, GameStatus, TimeBank, Timestamp};
use mtg_engine::replay::{replay, GameLog};

use super::gameplay::{
    clock_info, game_state_view, is_known, legal_actions_view, lose_on_time, submit,
    unmodified_state, OUT_OF_TIME_MESSAGE,
};
use crate::player_tokens::PlayerTokens;
use crate::store::StoredGame;
use mtg_server_sdk::model::ActionInput;
use mtg_server_sdk::output::GetGameStateOutput;
use mtg_server_sdk::server::protocol::rest_json_1::RestJson1;
use mtg_server_sdk::server::response::IntoResponse;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const START_MILLIS: u64 = 500_000;
const TEN_MINUTES_MILLIS: u64 = 600_000;
const FIRST_ACTION_COUNT: u64 = 7;
const IDLE_MILLIS: u64 = 1_000;
const THINKING_MILLIS: u64 = 250;
const FULL_RESPONSE_MIN_BYTES: usize = 2_000;
const IDLE_RESPONSE_MAX_BYTES: usize = 300;
const HAND_COPIES: usize = 7;

fn at(millis_after_start: u64) -> Timestamp {
    Timestamp::from_millis(START_MILLIS + millis_after_start)
}

/// A two-player game with cards in hand, so the full view is much larger
/// than the not-modified view.
fn stored_game(with_clock: bool) -> StoredGame {
    let mut state = two_player_game();
    for _ in 0..HAND_COPIES {
        for name in ["Mountain", "Lightning Bolt"] {
            let card = mtg_engine::cards::card_by_name(name)
                .expect("known card")
                .clone();
            let id = state.new_object_id();
            state.objects.insert(
                id,
                mtg_engine::game::card::CardInstance::new(id, ALICE, card),
            );
            state
                .player_zones
                .get_mut(ALICE)
                .expect("alice has a hand")
                .hand
                .insert(id);
        }
    }
    if with_clock {
        state.timing.clock = Some(GameClock::new(TimeBank::Ten));
        state.charge_clock(at(0));
    }
    StoredGame::new(state, PlayerTokens::default(), Format::Modern)
}

fn started_state(action_count: u64) -> GameState {
    let mut state = two_player_game();
    state.action_count = action_count;
    state
}

async fn response_bytes(output: GetGameStateOutput) -> usize {
    let response = IntoResponse::<RestJson1>::into_response(output);
    hyper::body::to_bytes(response.into_body())
        .await
        .expect("the body collects")
        .len()
}

#[test]
fn a_known_count_is_only_a_match_after_the_game_started() {
    let mut state = started_state(FIRST_ACTION_COUNT);
    for status in [
        GameStatus::WaitingForPlayers,
        GameStatus::ChoosingPlayOrder,
        GameStatus::ResolvingMulligans,
    ] {
        state.status = status;
        assert!(
            !is_known(&state, Some(FIRST_ACTION_COUNT as i32)),
            "{status:?}"
        );
    }
    state.status = GameStatus::InProgress;

    assert!(is_known(&state, Some(FIRST_ACTION_COUNT as i32)));
    assert!(!is_known(&state, Some(FIRST_ACTION_COUNT as i32 - 1)));
    assert!(!is_known(&state, None));
    assert!(!is_known(&state, Some(-1)));
}

#[test]
fn a_known_count_answers_without_the_game_state() {
    let game = stored_game(true);

    let full = game_state_view(&game, None, None, at(0));
    let known = game_state_view(&game, None, Some(game.state.action_count as i32), at(0));

    assert_eq!(known.not_modified, Some(true));
    assert!(known.players.is_empty());
    assert!(known.recent_events.is_empty());
    assert!(known.hand.is_none());
    assert!(known.pending_decision.is_none());
    assert!(known.clock.is_some());
    assert_eq!(known.action_count, full.action_count);
    assert_eq!(known.status, full.status);
    assert_eq!(known.game_id, full.game_id);
}

#[test]
fn an_unknown_count_gets_the_full_state() {
    let game = stored_game(false);

    let view = game_state_view(&game, None, Some(-1), at(0));

    assert_eq!(view.not_modified, None);
    assert_eq!(view.players.len(), game.state.players.len());
    assert_eq!(view.turn_number, game.state.turn_number as i32);
}

#[tokio::test]
async fn a_not_modified_state_is_far_smaller_than_the_full_state() {
    let game = stored_game(false);
    let full = game_state_view(&game, Some(ALICE), None, at(0));
    let idle = unmodified_state(&game.state, game.format);

    let full_bytes = response_bytes(full).await;
    let idle_bytes = response_bytes(idle).await;

    assert!(
        full_bytes >= FULL_RESPONSE_MIN_BYTES,
        "the full response was only {full_bytes} bytes"
    );
    assert!(
        idle_bytes <= IDLE_RESPONSE_MAX_BYTES,
        "the not-modified response was {idle_bytes} bytes"
    );
    println!("full state {full_bytes} bytes, not-modified state {idle_bytes} bytes");
    assert!(
        idle_bytes * 10 < full_bytes,
        "the idle poll did not cut 90%"
    );
}

#[test]
fn known_legal_actions_answer_without_the_actions_or_the_decision() {
    let mut state = started_state(FIRST_ACTION_COUNT);
    state.pending_decision = Some(mtg_engine::game::state::PendingDecision {
        player_id: ALICE.into(),
        kind: mtg_engine::game::state::DecisionKind::YesNo,
        prompt: "Answer".into(),
        continuation: mtg_engine::game::state::Continuation::after(
            mtg_engine::game::state::AnswerContinuation::Continue,
        ),
    });

    let known = legal_actions_view(&state, ALICE, Some(FIRST_ACTION_COUNT as i32));
    let full = legal_actions_view(&state, ALICE, None);

    assert_eq!(known.not_modified, Some(true));
    assert!(known.actions.is_empty());
    assert!(known.pending_decision.is_none());
    assert_eq!(full.not_modified, None);
    assert!(full.pending_decision.is_some());
    assert!(!full.actions.is_empty());
}

#[test]
fn a_stale_client_asking_for_legal_actions_gets_the_full_set() {
    let state = started_state(FIRST_ACTION_COUNT);

    let view = legal_actions_view(&state, ALICE, Some(FIRST_ACTION_COUNT as i32 - 1));

    assert_eq!(view.not_modified, None);
    assert_eq!(view.action_count, FIRST_ACTION_COUNT as i32);
    assert!(!view.actions.is_empty());
}

#[test]
fn the_clock_info_counts_the_running_player_down() {
    let game = stored_game(true);

    let info = clock_info(&game.state, at(IDLE_MILLIS)).expect("the game has a clock");

    assert_eq!(info.running_player_id.as_deref(), Some(ALICE));
    assert_eq!(info.timed_out_player_id, None);
    let alice = info
        .players
        .iter()
        .find(|player| player.player_id == ALICE)
        .expect("alice has a clock");
    let bob = info
        .players
        .iter()
        .find(|player| player.player_id == BOB)
        .expect("bob has a clock");
    assert_eq!(
        alice.remaining_millis,
        (TEN_MINUTES_MILLIS - IDLE_MILLIS) as i64
    );
    assert_eq!(bob.remaining_millis, TEN_MINUTES_MILLIS as i64);
}

#[test]
fn a_game_with_no_time_bank_has_no_clock_in_the_response() {
    let game = stored_game(false);

    assert!(clock_info(&game.state, at(IDLE_MILLIS)).is_none());
}

#[test]
fn a_player_with_no_time_left_loses_before_the_requested_action() {
    let mut state = stored_game(true).state;
    let late = at(TEN_MINUTES_MILLIS);
    let action = ActionInput::PassPriority(mtg_server_sdk::model::PassPriorityAction {});

    let submission = submit(&mut state, ALICE, &action, false, late).expect("the loss applies");

    let super::gameplay::Submission::OutOfTime(loss) = submission else {
        panic!("alice had no time left");
    };
    assert_eq!(loss.player_id, ALICE);
    assert!(matches!(loss.action.action, GameAction::LoseOnTime));
    assert_eq!(loss.action.now, Some(late));
    assert_eq!(state.status, GameStatus::Finished);
    assert!(state
        .get_player(ALICE)
        .is_some_and(|player| player.has_lost));
    let reading = state.clock_reading(late).expect("the clock");
    assert_eq!(reading.timed_out.as_deref(), Some(ALICE));
}

#[test]
fn a_player_with_time_left_applies_the_action_with_its_time() {
    let mut state = stored_game(true).state;
    let now = at(THINKING_MILLIS);
    let action = ActionInput::PassPriority(mtg_server_sdk::model::PassPriorityAction {});

    let submission = submit(&mut state, ALICE, &action, false, now).expect("the pass applies");

    let super::gameplay::Submission::Applied(logged) = submission else {
        panic!("alice had time left");
    };
    assert_eq!(logged.action.now, Some(now));
    let reading = state.clock_reading(now).expect("the clock");
    assert_eq!(reading.running.as_deref(), Some(BOB));
    assert_eq!(
        reading
            .remaining_millis
            .iter()
            .find(|(id, _)| id == ALICE)
            .map(|(_, left)| *left),
        Some(TEN_MINUTES_MILLIS - THINKING_MILLIS)
    );
}

#[test]
fn a_loss_on_time_replays_the_same_clock() {
    let mut state = stored_game(true).state;
    let starting_state = state.clone();
    let now = at(TEN_MINUTES_MILLIS);
    let loss = lose_on_time(&mut state, now)
        .expect("the loss applies")
        .expect("alice has no time left");
    let log = GameLog {
        starting_state,
        actions: vec![loss],
    };

    let rebuilt = replay(&log).expect("the loss replays");

    assert_eq!(
        serde_json::to_value(&rebuilt).expect("serializes"),
        serde_json::to_value(&state).expect("serializes")
    );
}

#[test]
fn an_untimed_action_leaves_the_clock_as_it_is() {
    let mut state = stored_game(true).state;
    let before = state.timing.clock.clone();

    LoggedAction::new(ALICE, GameAction::PassPriority)
        .apply(&mut state)
        .expect("the pass applies");

    let clock = state.timing.clock.expect("the clock");
    assert_eq!(
        clock.remaining_millis,
        before.expect("the clock").remaining_millis
    );
}

#[test]
fn the_log_stores_the_action_and_its_time_in_one_object() {
    let logged = LoggedAction {
        player_id: ALICE.into(),
        action: TimedAction {
            action: GameAction::LoseOnTime,
            now: Some(at(0)),
        },
    };

    let json = serde_json::to_value(&logged).expect("serializes");

    assert_eq!(json["playerId"], ALICE);
    assert_eq!(json["action"]["type"], "loseOnTime");
    assert_eq!(json["action"]["now"], START_MILLIS);
    let read: LoggedAction = serde_json::from_value(json).expect("deserializes");
    assert!(matches!(read.action.action, GameAction::LoseOnTime));
    assert_eq!(read.action.now, Some(at(0)));
}

#[test]
fn the_log_of_a_game_before_clocks_has_no_time() {
    let json = serde_json::json!({
        "playerId": ALICE,
        "action": { "type": "passPriority" }
    });

    let read: LoggedAction = serde_json::from_value(json).expect("deserializes");

    assert_eq!(read.action.now, None);
}

#[test]
fn no_player_loses_while_the_game_has_time_left() {
    let mut state = stored_game(true).state;

    assert!(lose_on_time(&mut state, at(0)).expect("no loss").is_none());
    assert!(state.players.iter().all(|player| !player.has_lost));
    assert_eq!(
        OUT_OF_TIME_MESSAGE,
        "the game ended because a player ran out of time"
    );
}
