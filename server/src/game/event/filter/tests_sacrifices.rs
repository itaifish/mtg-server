use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::state::tests_helper::{add_creature, add_watcher, triggers_from, two_player_game};

const ALICE: &str = "alice";
const BOB: &str = "bob";

// CR 701.21a: "Whenever you sacrifice a permanent" sees only the sacrifices
// of the controller of the ability.
#[test]
fn a_sacrifice_trigger_ignores_the_sacrifice_of_another_player() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, BOB, TriggerEvent::Sacrifices, vec![]);
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.sacrifice(ALICE, creature);

    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn a_sacrifice_trigger_sees_the_sacrifice_of_its_controller() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::Sacrifices, vec![]);
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.sacrifice(ALICE, creature);

    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn a_filter_for_an_opponent_does_not_widen_a_sacrifice_trigger() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        BOB,
        TriggerEvent::Sacrifices,
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent)],
    );
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.sacrifice(ALICE, creature);

    assert_eq!(triggers_from(&state, watcher), 0);
}
