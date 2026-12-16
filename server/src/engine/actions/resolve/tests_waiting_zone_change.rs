//! CR 608.2n with CR 616.1: a resolved spell whose move to the graveyard
//! waits on a replacement choice.

use super::resolve_top_of_stack;
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    free_spell, in_hand, life, main_phase_game, ALICE, BOB,
};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::stack::StackEntry;
use crate::game::state::tests_helper::add_redirect;
use crate::game::state::{AnswerContinuation, DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;
const LIFE_GAINED: u32 = 3;
const NO_X: u32 = 0;
const FIRST_OPTION: u32 = 0;

fn instant_on_the_stack(state: &mut GameState) -> ObjectId {
    let effect = Effect::GainLife {
        amount: Value::Constant(LIFE_GAINED),
        player: PlayerSpec::Controller,
    };
    let instant = in_hand(state, ALICE, free_spell(CardType::Instant, effect));
    state.push_to_stack(StackEntry::spell(instant, ALICE, vec![], NO_X));
    instant
}

/// Two effects replace a move to the graveyard and name different zones.
fn graveyard_choice(state: &mut GameState) {
    add_redirect(state, BOB, ZoneType::Graveyard, ZoneType::Exile);
    add_redirect(state, BOB, ZoneType::Graveyard, ZoneType::Hand);
}

fn asks_for_a_replacement(state: &GameState, object_id: ObjectId) -> bool {
    state.pending_decision.as_ref().is_some_and(|decision| {
        decision.player_id == ALICE
            && matches!(
                &decision.continuation.answer,
                AnswerContinuation::ZoneReplacement { change, .. } if change.object_id == object_id
            )
    })
}

#[test]
fn a_resolved_instant_goes_to_the_graveyard() {
    let mut state = main_phase_game();
    let instant = instant_on_the_stack(&mut state);

    resolve_top_of_stack(&mut state).unwrap();

    assert_eq!(state.player_zones[ALICE].graveyard, [instant]);
    assert!(state.pending_decision.is_none());
}

#[test]
fn a_resolved_instant_that_waits_on_a_choice_asks_its_controller() {
    let mut state = main_phase_game();
    graveyard_choice(&mut state);
    let instant = instant_on_the_stack(&mut state);

    resolve_top_of_stack(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAINED as i32);
    assert!(asks_for_a_replacement(&state, instant));
    assert!(state.stack.contains(&instant));
    assert!(state.pending_zone_changes.is_empty());
}

#[test]
fn the_instant_leaves_the_stack_once_the_choice_is_made() {
    let mut state = main_phase_game();
    graveyard_choice(&mut state);
    let instant = instant_on_the_stack(&mut state);
    resolve_top_of_stack(&mut state).unwrap();

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![FIRST_OPTION])).unwrap();

    assert!(!state.stack.contains(&instant));
    assert!(state.exile.contains(&instant) || state.is_in_hand(ALICE, instant));
    assert!(state.player_zones[ALICE].graveyard.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAINED as i32);
}
