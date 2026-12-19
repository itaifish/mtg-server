use super::process_pending_triggers;
use crate::engine::actions::tests_support::{
    chosen, creature, land, main_phase_game, object_targets, on_battlefield, pass_all,
    pending_trigger, ALICE, BOB,
};
use crate::engine::actions::{choose_trigger_targets, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::effect::extended::{EffectMode, ExtendedCondition, ExtendedEffect, RaisedModeMax};
use crate::game::effect::{Condition, Effect, PlayerSpec, TargetKind, Value};
use crate::game::stack::StackEntryKind;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const GAIN_MODE: u32 = 0;
const TAP_MODE: u32 = 1;
const EVERY_MODE: u32 = 2;
const LIFE: u32 = 3;
const STARTING_LIFE: i32 = 20;

fn gain_life() -> EffectMode {
    EffectMode {
        label: "You gain 3 life.".into(),
        effect: Effect::GainLife {
            amount: Value::Constant(LIFE),
            player: PlayerSpec::Controller,
        },
    }
}

fn tap_creature() -> EffectMode {
    EffectMode {
        label: "Tap target creature.".into(),
        effect: Effect::Tap {
            target: chosen(0, TargetKind::Creature),
        },
    }
}

fn modal(min: u32, modes: Vec<EffectMode>, raised_max: Option<RaisedModeMax>) -> Effect {
    ExtendedEffect::ChooseModes {
        min,
        max: 1,
        modes,
        raised_max,
    }
    .into()
}

fn hand_empty_raises_max() -> Option<RaisedModeMax> {
    Some(RaisedModeMax {
        condition: Condition::Extended(ExtendedCondition::HandEmpty),
        max: EVERY_MODE,
    })
}

fn game_with_trigger(effect: Effect) -> (GameState, [ObjectId; 2]) {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    let creatures = [
        on_battlefield(&mut state, BOB, creature(1, 1)),
        on_battlefield(&mut state, BOB, creature(2, 2)),
    ];
    state
        .pending_triggers
        .push(pending_trigger(source, ALICE, effect));
    process_pending_triggers(&mut state);
    (state, creatures)
}

fn stacked_effect(state: &GameState) -> &Effect {
    match &state.stack.entries()[0].kind {
        StackEntryKind::Ability { effect, .. } => effect,
        StackEntryKind::Spell { .. } => panic!("expected an ability"),
    }
}

fn life(state: &GameState) -> i32 {
    state.get_player(ALICE).unwrap().life_total
}

#[test]
fn modes_of_a_trigger_are_chosen_before_it_goes_on_the_stack() {
    let (state, _) = game_with_trigger(modal(1, vec![gain_life(), tap_creature()], None));

    assert!(state.stack.is_empty());
    assert_eq!(state.pending_triggers.len(), 1);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 1, max: 1, .. }
    ));
}

#[test]
fn the_chosen_mode_is_the_effect_on_the_stack() {
    let (mut state, _) = game_with_trigger(modal(1, vec![gain_life(), tap_creature()], None));

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![GAIN_MODE])).unwrap();

    assert!(state.pending_triggers.is_empty());
    assert!(matches!(stacked_effect(&state), Effect::Sequence(effects) if effects.len() == 1));
    pass_all(&mut state).unwrap();
    assert_eq!(life(&state), STARTING_LIFE + 3);
}

// CR 601.2c, 603.3d: the targets are chosen after the modes, and only for
// the chosen modes.
#[test]
fn targets_of_the_chosen_mode_are_chosen_after_the_mode() {
    let (mut state, creatures) =
        game_with_trigger(modal(1, vec![gain_life(), tap_creature()], None));

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![TAP_MODE])).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
    choose_trigger_targets(&mut state, ALICE, object_targets(&[creatures[0]])).unwrap();

    assert_eq!(
        state.stack.entries()[0].targets,
        object_targets(&[creatures[0]])
    );
}

#[test]
fn a_mode_without_targets_asks_for_no_targets() {
    let (mut state, _) = game_with_trigger(modal(1, vec![gain_life(), tap_creature()], None));

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![GAIN_MODE])).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.len(), 1);
    assert!(state.stack.entries()[0].targets.is_empty());
}

#[test]
fn with_no_more_modes_than_the_minimum_there_is_no_choice() {
    let (state, _) = game_with_trigger(modal(EVERY_MODE, vec![gain_life(), gain_life()], None));

    assert!(state.pending_decision.is_none());
    assert!(matches!(stacked_effect(&state), Effect::Sequence(effects) if effects.len() == 2));
}

// CR 603.4: a condition on the number of modes is read as the modes are
// chosen.
#[test]
fn a_condition_that_holds_raises_the_most_modes() {
    let (state, _) = game_with_trigger(modal(
        1,
        vec![gain_life(), tap_creature()],
        hand_empty_raises_max(),
    ));

    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode {
            max: EVERY_MODE,
            ..
        }
    ));
}

#[test]
fn modes_are_chosen_in_printed_order() {
    let (mut state, creatures) = game_with_trigger(modal(
        1,
        vec![gain_life(), tap_creature()],
        hand_empty_raises_max(),
    ));

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![TAP_MODE, GAIN_MODE]),
    )
    .unwrap();
    choose_trigger_targets(&mut state, ALICE, object_targets(&[creatures[1]])).unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state), STARTING_LIFE + 3);
    assert!(state.objects[&creatures[1]].tapped);
}

#[test]
fn an_answer_outside_the_range_leaves_the_choice_pending() {
    let (mut state, _) = game_with_trigger(modal(1, vec![gain_life(), tap_creature()], None));

    let result = resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![GAIN_MODE, TAP_MODE]),
    );

    assert!(result.is_err());
    assert!(state.pending_decision.is_some());
    assert_eq!(state.pending_triggers.len(), 1);
}
