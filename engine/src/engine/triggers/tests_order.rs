use super::process_pending_triggers;
use crate::engine::actions::tests_support::{gain_life_trigger, keep_trigger_order, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::GameState;

const FIRST_SOURCE: ObjectId = 10;
const SECOND_SOURCE: ObjectId = 11;
const BOB_INDEX: usize = 1;
const FIRST_DESCRIPTION: &str = "the first ability";

fn stack_controllers(state: &GameState) -> Vec<&str> {
    state
        .stack
        .entries()
        .iter()
        .map(|entry| entry.controller.as_str())
        .collect()
}

#[test]
fn the_abilities_of_the_active_player_go_on_the_stack_first() {
    let mut state = two_player_game();
    state.active_player_index = BOB_INDEX;
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, ALICE));
    state
        .pending_triggers
        .push(gain_life_trigger(SECOND_SOURCE, BOB));

    process_pending_triggers(&mut state);

    assert_eq!(stack_controllers(&state), vec![BOB, ALICE]);
}

#[test]
fn the_first_option_keeps_the_abilities_of_one_source_in_the_order_they_triggered_in() {
    let mut state = two_player_game();
    let mut first = gain_life_trigger(FIRST_SOURCE, ALICE);
    first.description = FIRST_DESCRIPTION.into();
    state.pending_triggers.push(first);
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, ALICE));

    process_pending_triggers(&mut state);
    keep_trigger_order(&mut state);

    assert!(state.pending_decision.is_none());
    let StackEntryKind::Ability { description, .. } = &state.stack.entries()[0].kind else {
        panic!("a triggered ability is on the stack");
    };
    assert_eq!(description, FIRST_DESCRIPTION);
}

#[test]
fn the_abilities_of_a_player_who_left_the_game_are_dropped() {
    let mut state = two_player_game();
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, BOB));
    state.eliminate_player(BOB);

    process_pending_triggers(&mut state);

    assert!(state.pending_triggers.is_empty());
    assert!(state.stack.is_empty());
}

#[test]
fn an_ability_on_the_stack_starts_a_new_round_of_passes() {
    let mut state = two_player_game();
    state.players_passed.insert(ALICE.into());
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, BOB));

    process_pending_triggers(&mut state);

    assert!(state.players_passed.is_empty());
}
