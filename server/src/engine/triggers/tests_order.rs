use super::process_pending_triggers;
use crate::engine::actions::tests_support::{gain_life_trigger, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::GameState;

const FIRST_SOURCE: ObjectId = 10;
const SECOND_SOURCE: ObjectId = 11;
const BOB_INDEX: usize = 1;

fn stack_controllers(state: &GameState) -> Vec<&str> {
    state
        .stack
        .entries()
        .iter()
        .map(|entry| entry.controller.as_str())
        .collect()
}

fn stack_sources(state: &GameState) -> Vec<ObjectId> {
    state
        .stack
        .entries()
        .iter()
        .map(|entry| entry.source_id())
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
fn the_abilities_of_one_player_keep_the_order_they_triggered_in() {
    let mut state = two_player_game();
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, ALICE));
    state
        .pending_triggers
        .push(gain_life_trigger(SECOND_SOURCE, ALICE));

    process_pending_triggers(&mut state);

    assert_eq!(stack_sources(&state), vec![FIRST_SOURCE, SECOND_SOURCE]);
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
