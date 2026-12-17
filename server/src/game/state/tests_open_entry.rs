use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::tests_support::{creature, main_phase_game, ALICE};
use crate::game::event::TriggerEvent;
use crate::game::state::tests_helper::{add_object, add_watcher, triggers_from};
use crate::game::zone::ZoneType;

const SIZE: i32 = 1;

// CR 603.6a, 117.5: this is what a release build does with a group that
// is still open as a player would receive priority. The events it held
// are emitted, so the enters abilities trigger.
#[test]
fn a_group_left_open_is_finished_and_its_entry_events_are_emitted() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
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
    assert_eq!(triggers_from(&state, watcher), 0);

    state.finish_open_entry_with_error();

    assert!(state.simultaneous_entry.is_none());
    assert_eq!(triggers_from(&state, watcher), 1);
}
