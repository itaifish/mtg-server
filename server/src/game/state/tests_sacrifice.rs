use super::tests_helper::{add_creature, add_watcher, triggers_from, two_player_game};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};

const ALICE: &str = "alice";
const BOB: &str = "bob";

// CR 701.21a: the controller moves the permanent to its owner's graveyard,
// and "whenever you sacrifice" sees it.
#[test]
fn a_sacrificed_permanent_goes_to_the_graveyard_and_triggers_a_sacrifice_ability() {
    let mut state = two_player_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::Sacrifices,
        vec![TriggerFilter::ControlledBy(TriggerPlayerRef::You)],
    );
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.sacrifice(ALICE, creature);

    assert!(!state.battlefield.contains(&creature));
    assert!(state.player_zones[ALICE].graveyard.contains(&creature));
    assert_eq!(triggers_from(&state, watcher), 1);
}

// CR 701.21a: a player can't sacrifice a permanent they don't control.
#[test]
fn a_player_cannot_sacrifice_another_players_permanent() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, BOB, TriggerEvent::Sacrifices, vec![]);
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.sacrifice(BOB, creature);

    assert!(state.battlefield.contains(&creature));
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn a_permanent_put_into_the_graveyard_another_way_is_not_sacrificed() {
    let mut state = two_player_game();
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::Sacrifices, vec![]);
    let creature = add_creature(&mut state, ALICE, 2, 2);

    state.send_to_graveyard(creature);

    assert_eq!(triggers_from(&state, watcher), 0);
}
