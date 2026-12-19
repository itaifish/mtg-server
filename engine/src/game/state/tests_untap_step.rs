use super::tests_helper::{add_creature, two_player_game};
use crate::game::phases_and_steps::{BeginningStep, EndingStep, Phase};

const ALICE: &str = "alice";
const BOB: &str = "bob";

/// CR 502.4: no player receives priority during the untap step, so a new
/// turn waits in its upkeep with the active player's permanents untapped.
#[test]
fn a_new_turn_gives_its_first_priority_in_the_upkeep() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, BOB, 2, 2);
    state.objects.get_mut(&creature).unwrap().tapped = true;
    state.phase = Phase::Ending(EndingStep::Cleanup);

    state.advance_turn();

    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert_eq!(state.active_player().id, BOB);
    assert_eq!(state.priority_player().id, BOB);
    assert!(!state.objects[&creature].tapped);
    assert!(state.first_upkeeps_started.contains(BOB));
    assert!(!state.first_upkeeps_started.contains(ALICE));
}
