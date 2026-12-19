use super::process_pending_triggers;
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{gain_life_trigger, main_phase_game, ALICE, BOB};
use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const FIRST_SOURCE: ObjectId = 10;
const SECOND_SOURCE: ObjectId = 11;
const THIRD_SOURCE: ObjectId = 12;

fn stack_sources(state: &GameState) -> Vec<ObjectId> {
    state
        .stack
        .entries()
        .iter()
        .map(|entry| entry.source_id())
        .collect()
}

fn two_triggers_for_alice() -> GameState {
    let mut state = main_phase_game();
    state
        .pending_triggers
        .push(gain_life_trigger(FIRST_SOURCE, ALICE));
    state
        .pending_triggers
        .push(gain_life_trigger(SECOND_SOURCE, ALICE));
    state
}

// CR 603.3b
#[test]
fn a_player_with_two_abilities_chooses_their_order() {
    let mut state = two_triggers_for_alice();

    process_pending_triggers(&mut state);

    let decision = state.pending_decision.clone().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(
        decision.kind,
        DecisionKind::OrderObjects {
            objects: vec![FIRST_SOURCE, SECOND_SOURCE]
        }
    );
    assert!(state.stack.is_empty());
}

#[test]
fn the_abilities_go_on_the_stack_in_the_chosen_order() {
    let mut state = two_triggers_for_alice();
    process_pending_triggers(&mut state);

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Order(vec![SECOND_SOURCE, FIRST_SOURCE]),
    )
    .unwrap();

    assert_eq!(stack_sources(&state), vec![SECOND_SOURCE, FIRST_SOURCE]);
    assert!(state.triggers_ordered_by.is_none());
}

#[test]
fn each_player_orders_only_their_abilities_in_apnap_order() {
    let mut state = two_triggers_for_alice();
    state
        .pending_triggers
        .insert(0, gain_life_trigger(THIRD_SOURCE, BOB));
    process_pending_triggers(&mut state);

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Order(vec![SECOND_SOURCE, FIRST_SOURCE]),
    )
    .unwrap();

    assert_eq!(
        stack_sources(&state),
        vec![SECOND_SOURCE, FIRST_SOURCE, THIRD_SOURCE]
    );
}

#[test]
fn an_order_that_leaves_out_an_ability_is_illegal() {
    let mut state = two_triggers_for_alice();
    process_pending_triggers(&mut state);

    let result = resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Order(vec![SECOND_SOURCE]),
    );

    assert!(result.is_err());
    assert!(state.pending_decision.is_some());
}
