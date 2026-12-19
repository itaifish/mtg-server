use super::resolve_choice;
use super::tests_support::{cast_and_resolve, main_phase_game, ALICE};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::state::tests_helper::stack_library;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

fn library_names(state: &GameState) -> Vec<String> {
    state.player_zones[ALICE]
        .library
        .iter()
        .rev()
        .map(|id| state.objects[id].definition.name.clone())
        .collect()
}

fn graveyard_names(state: &GameState) -> Vec<String> {
    state.player_zones[ALICE]
        .graveyard
        .iter()
        .rev()
        .map(|id| state.objects[id].definition.name.clone())
        .collect()
}

#[test]
fn scry_puts_the_chosen_card_on_the_bottom_and_the_rest_on_top() {
    let mut state = main_phase_game();
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);
    cast_and_resolve(
        &mut state,
        Effect::Scry {
            count: Value::Constant(2),
            player: PlayerSpec::Controller,
        },
        vec![],
    )
    .unwrap();

    // Mountain goes to the bottom, Plains stays on top.
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(false)).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(library_names(&state), vec!["Plains", "Swamp", "Mountain"]);
}

#[test]
fn scry_can_order_the_cards_that_go_back_on_top() {
    let mut state = main_phase_game();
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);
    cast_and_resolve(
        &mut state,
        Effect::Scry {
            count: Value::Constant(2),
            player: PlayerSpec::Controller,
        },
        vec![],
    )
    .unwrap();

    // Both stay on top, then choose Plains first and Mountain second.
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(false)).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(false)).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    let options = match &decision.kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected an ordering choice, got {other:?}"),
    };
    let plains = options.iter().position(|name| name == "Plains").unwrap() as u32;
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![plains])).unwrap();
    assert!(state.pending_decision.is_none());

    assert_eq!(library_names(&state), vec!["Plains", "Mountain", "Swamp"]);
}

#[test]
fn scry_can_order_the_cards_that_go_to_the_bottom() {
    let mut state = main_phase_game();
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);
    cast_and_resolve(
        &mut state,
        Effect::Scry {
            count: Value::Constant(2),
            player: PlayerSpec::Controller,
        },
        vec![],
    )
    .unwrap();

    // Both go to the bottom, then choose Mountain above Plains.
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    let options = match &decision.kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected an ordering choice, got {other:?}"),
    };
    let mountain = options.iter().position(|name| name == "Mountain").unwrap() as u32;
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![mountain])).unwrap();
    assert!(state.pending_decision.is_none());

    assert_eq!(library_names(&state), vec!["Swamp", "Mountain", "Plains"]);
}

#[test]
fn surveil_puts_the_chosen_card_in_the_graveyard() {
    let mut state = main_phase_game();
    stack_library(&mut state, ALICE, &["Mountain", "Plains", "Swamp"]);
    cast_and_resolve(
        &mut state,
        Effect::Surveil {
            count: Value::Constant(2),
            player: PlayerSpec::Controller,
        },
        vec![],
    )
    .unwrap();

    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();
    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(false)).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(library_names(&state), vec!["Plains", "Swamp"]);
    // The spell that resolved goes to the graveyard too.
    assert_eq!(graveyard_names(&state), vec!["Test Spell", "Mountain"]);
}

#[test]
fn scry_zero_does_nothing() {
    let mut state = main_phase_game();
    stack_library(&mut state, ALICE, &["Mountain", "Plains"]);
    cast_and_resolve(
        &mut state,
        Effect::Scry {
            count: Value::Constant(0),
            player: PlayerSpec::Controller,
        },
        vec![],
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(library_names(&state), vec!["Mountain", "Plains"]);
}
