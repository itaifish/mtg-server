//! A release build compiles `debug_assert!` out, so these tests run only
//! with `cargo test --release`. A debug build stops on the same states.

use super::etb::put_on_battlefield;
use super::tests_support::{creature, main_phase_game, ALICE};
use super::{check_state_and_triggers, process_auto_passes};
use crate::game::event::TriggerEvent;
use crate::game::state::tests_helper::{add_object, add_watcher};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const SIZE: i32 = 1;

/// A game where a creature entered in a group that no work will finish.
fn game_with_a_group_left_open() -> GameState {
    let mut state = main_phase_game();
    add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );
    state.begin_simultaneous_entry();
    let entering = add_object(&mut state, ALICE, creature(SIZE, SIZE));
    put_on_battlefield(&mut state, entering, false);
    state
}

// CR 603.6a, 117.5: the held entry events are emitted before a player
// receives priority, so the enters abilities trigger.
#[test]
fn a_group_left_open_is_finished_before_the_state_based_checks() {
    let mut state = game_with_a_group_left_open();
    assert!(state.stack.is_empty());

    check_state_and_triggers(&mut state);

    assert!(state.simultaneous_entry.is_none());
    assert_eq!(state.stack.len(), 1);
}

// CR 603.6a, 117.5
#[test]
fn a_group_left_open_is_finished_when_the_auto_passes_stop() {
    let mut state = game_with_a_group_left_open();

    process_auto_passes(&mut state).unwrap();

    assert!(state.simultaneous_entry.is_none());
}
