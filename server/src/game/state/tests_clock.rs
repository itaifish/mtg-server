use std::time::{Duration, UNIX_EPOCH};

use super::clock::{GameClock, TimeBank, Timestamp, LOBBY_IDLE_LIMIT};
use super::tests_helper::{add_creature, two_player_game};
use super::{
    AnswerContinuation, AttackTarget, AttackerInfo, CombatState, Continuation, DecisionKind,
    GameState, GameStatus, PendingDecision,
};
use crate::game::phases_and_steps::{CombatStep, Phase};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const BOB_SEAT: usize = 1;
const START_MILLIS: u64 = 1_000_000;
const TEN_MINUTES_MILLIS: u64 = 600_000;
const THINKING_MILLIS: u64 = 42_000;
const ONE_MILLI: u64 = 1;
const ATTACKER_SIZE: i32 = 2;

fn at(millis_after_start: u64) -> Timestamp {
    Timestamp::from_millis(START_MILLIS + millis_after_start)
}

fn idle_limit_millis() -> u64 {
    u64::try_from(LOBBY_IDLE_LIMIT.as_millis()).expect("the limit fits")
}

/// An in-progress game with a ten-minute bank whose clock started at
/// `at(0)`. Alice is the active player and has priority.
fn timed_game() -> GameState {
    let mut state = two_player_game();
    state.timing.clock = Some(GameClock::new(TimeBank::Ten));
    state.charge_clock(at(0));
    state
}

fn remaining(state: &GameState, now: Timestamp, player_id: &str) -> u64 {
    let reading = state.clock_reading(now).expect("the game has a clock");
    reading
        .remaining_millis
        .into_iter()
        .find(|(id, _)| id == player_id)
        .expect("the player has a clock")
        .1
}

fn bob_must_block(state: &mut GameState) {
    let attacker = add_creature(state, ALICE, ATTACKER_SIZE, ATTACKER_SIZE);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        ..CombatState::default()
    });
}

#[test]
fn each_preset_gives_its_minutes() {
    let presets = [
        (TimeBank::Ten, 600_000),
        (TimeBank::TwentyFive, 1_500_000),
        (TimeBank::Fifty, 3_000_000),
    ];
    for (bank, millis) in presets {
        assert_eq!(bank.millis(), millis, "{bank:?}");
    }
}

#[test]
fn a_timestamp_counts_millis_since_the_unix_epoch() {
    let time = UNIX_EPOCH + Duration::from_millis(START_MILLIS);

    assert_eq!(Timestamp::from(time), Timestamp::from_millis(START_MILLIS));
}

#[test]
fn the_game_waits_on_the_player_with_priority() {
    let state = timed_game();

    assert_eq!(state.player_to_act().map(String::as_str), Some(ALICE));
}

#[test]
fn the_game_waits_on_the_player_who_must_answer_a_decision() {
    let mut state = timed_game();
    state.pending_decision = Some(PendingDecision {
        player_id: BOB.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    });

    assert_eq!(state.player_to_act().map(String::as_str), Some(BOB));
}

#[test]
fn the_game_waits_on_the_defending_player_who_has_not_declared_blockers() {
    let mut state = timed_game();
    bob_must_block(&mut state);

    assert_eq!(state.player_to_act().map(String::as_str), Some(BOB));
}

#[test]
fn the_game_waits_on_the_priority_holder_once_blockers_are_declared() {
    let mut state = timed_game();
    bob_must_block(&mut state);
    state
        .combat
        .as_mut()
        .expect("combat is set")
        .blockers_declared = true;

    assert_eq!(state.player_to_act().map(String::as_str), Some(ALICE));
}

#[test]
fn the_game_waits_on_nobody_outside_a_game_in_progress() {
    let statuses = [
        GameStatus::WaitingForPlayers,
        GameStatus::ChoosingPlayOrder,
        GameStatus::ResolvingMulligans,
        GameStatus::Finished,
    ];
    for status in statuses {
        let mut state = timed_game();
        state.status = status;

        assert_eq!(state.player_to_act(), None, "{status:?}");
    }
}

#[test]
fn a_reading_takes_running_time_from_the_player_to_act_only() {
    let state = timed_game();
    let now = at(THINKING_MILLIS);

    assert_eq!(
        remaining(&state, now, ALICE),
        TEN_MINUTES_MILLIS - THINKING_MILLIS
    );
    assert_eq!(remaining(&state, now, BOB), TEN_MINUTES_MILLIS);
    let reading = state.clock_reading(now).expect("the game has a clock");
    assert_eq!(reading.running.as_deref(), Some(ALICE));
    assert_eq!(reading.timed_out, None);
}

#[test]
fn a_reading_does_not_change_the_stored_clock() {
    let state = timed_game();
    let before = state.timing.clock.clone();

    state.clock_reading(at(THINKING_MILLIS));

    assert_eq!(state.timing.clock, before);
}

#[test]
fn a_charge_keeps_the_time_spent_after_priority_passes() {
    let mut state = timed_game();

    state.charge_clock(at(THINKING_MILLIS));
    state.priority_index = BOB_SEAT;
    let later = at(THINKING_MILLIS + THINKING_MILLIS);

    assert_eq!(
        remaining(&state, later, ALICE),
        TEN_MINUTES_MILLIS - THINKING_MILLIS
    );
    assert_eq!(
        remaining(&state, later, BOB),
        TEN_MINUTES_MILLIS - THINKING_MILLIS
    );
}

#[test]
fn a_charge_never_takes_more_than_the_bank() {
    let mut state = timed_game();
    let late = at(TEN_MINUTES_MILLIS + THINKING_MILLIS);

    state.charge_clock(late);

    assert_eq!(remaining(&state, late, ALICE), 0);
}

#[test]
fn a_charge_at_an_earlier_time_takes_nothing_and_keeps_the_later_time() {
    let mut state = timed_game();
    state.charge_clock(at(THINKING_MILLIS));
    let charged = state.timing.clock.clone();

    state.charge_clock(at(0));

    assert_eq!(state.timing.clock, charged);
}

#[test]
fn the_clock_starts_at_the_first_charge_of_a_game_in_progress() {
    let mut state = two_player_game();
    state.timing.clock = Some(GameClock::new(TimeBank::Ten));
    state.status = GameStatus::ResolvingMulligans;

    state.charge_clock(at(0));
    let started = state
        .timing
        .clock
        .as_ref()
        .and_then(|clock| clock.charged_at);
    assert_eq!(started, None);

    state.status = GameStatus::InProgress;
    state.charge_clock(at(THINKING_MILLIS));
    assert_eq!(
        remaining(&state, at(THINKING_MILLIS), ALICE),
        TEN_MINUTES_MILLIS
    );
    assert_eq!(
        remaining(&state, at(THINKING_MILLIS + ONE_MILLI), ALICE),
        TEN_MINUTES_MILLIS - ONE_MILLI
    );
}

#[test]
fn a_player_is_out_of_time_from_the_moment_the_bank_is_empty() {
    let state = timed_game();

    assert_eq!(state.out_of_time(at(TEN_MINUTES_MILLIS - ONE_MILLI)), None);
    assert_eq!(
        state
            .out_of_time(at(TEN_MINUTES_MILLIS))
            .map(String::as_str),
        Some(ALICE)
    );
}

#[test]
fn a_game_with_no_clock_never_runs_out_of_time() {
    let state = two_player_game();

    assert_eq!(state.clock_reading(at(TEN_MINUTES_MILLIS)), None);
    assert_eq!(state.out_of_time(Timestamp::from_millis(u64::MAX)), None);
}

#[test]
fn a_time_out_is_recorded_on_the_clock() {
    let mut state = timed_game();

    state.record_time_out(ALICE);

    let reading = state.clock_reading(at(0)).expect("the game has a clock");
    assert_eq!(reading.timed_out.as_deref(), Some(ALICE));
    assert_eq!(remaining(&state, at(0), ALICE), 0);
}

#[test]
fn a_lobby_expires_after_the_idle_limit() {
    let mut state = two_player_game();
    state.status = GameStatus::WaitingForPlayers;
    state.touch_lobby(at(0));

    assert!(!state.lobby_expired(at(idle_limit_millis())));
    assert!(state.lobby_expired(at(idle_limit_millis() + ONE_MILLI)));
}

#[test]
fn a_change_to_a_lobby_restarts_the_idle_limit() {
    let mut state = two_player_game();
    state.status = GameStatus::ResolvingMulligans;
    state.touch_lobby(at(0));

    state.touch_lobby(at(idle_limit_millis()));

    assert!(!state.lobby_expired(at(idle_limit_millis() + ONE_MILLI)));
}

#[test]
fn a_started_game_never_expires_as_a_lobby() {
    for status in [GameStatus::InProgress, GameStatus::Finished] {
        let mut state = two_player_game();
        state.status = GameStatus::WaitingForPlayers;
        state.touch_lobby(at(0));
        state.status = status;

        state.touch_lobby(at(THINKING_MILLIS));

        assert!(
            !state.lobby_expired(Timestamp::from_millis(u64::MAX)),
            "{status:?}"
        );
        assert_eq!(state.timing.lobby_changed_at, Some(at(0)), "{status:?}");
    }
}

#[test]
fn a_game_saved_before_the_clock_loads_with_no_time_limit() {
    let mut json = serde_json::to_value(two_player_game()).expect("serializes");
    json.as_object_mut()
        .expect("the state is an object")
        .remove("timing");

    let state: GameState = serde_json::from_value(json).expect("deserializes");

    assert!(state.timing.clock.is_none());
    assert!(!state.lobby_expired(Timestamp::from_millis(u64::MAX)));
}
