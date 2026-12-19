use crate::engine::actions::check_state_and_triggers;
use crate::engine::actions::tests_support::{main_phase_game, ALICE};
use crate::game::state::{Continuation, DecisionKind, PendingDecision};

#[test]
fn a_finished_group_lets_the_player_receive_priority() {
    let mut state = main_phase_game();
    state.enter_together(|_| {});

    check_state_and_triggers(&mut state);

    assert!(state.simultaneous_entry.is_none());
}

// CR 603.6a, 117.5: a group left open is a bug that tests catch.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "a player receives priority while permanents entering together")]
fn a_group_left_open_fails_before_a_player_receives_priority() {
    let mut state = main_phase_game();
    state.begin_simultaneous_entry();

    check_state_and_triggers(&mut state);
}

#[test]
fn a_group_may_stay_open_while_a_player_decides() {
    let mut state = main_phase_game();
    state.begin_simultaneous_entry();
    state.pending_decision = Some(PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::default(),
    });

    check_state_and_triggers(&mut state);

    assert!(state.simultaneous_entry.is_some());
}
