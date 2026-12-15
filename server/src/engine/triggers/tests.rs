use super::process_pending_triggers;
use crate::engine::actions::tests_support::{gain_life_trigger, ALICE};
use crate::game::state::tests_helper::two_player_game;

const SOURCE: u64 = 10;

#[test]
fn process_puts_triggers_on_stack() {
    let mut state = two_player_game();
    state
        .pending_triggers
        .push(gain_life_trigger(SOURCE, ALICE));

    process_pending_triggers(&mut state);

    assert!(state.pending_triggers.is_empty());
    assert_eq!(state.stack.len(), 1);
    assert_eq!(state.stack.entries()[0].controller, ALICE);
    assert!(state.stack.entries()[0].targets.is_empty());
}
