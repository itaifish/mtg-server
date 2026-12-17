use super::process_pending_triggers;
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    chosen, creature, land, main_phase_game, on_battlefield, pending_trigger, ALICE, BOB,
};
use crate::game::effect::extended::{EffectMode, ExtendedEffect};
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::PendingTrigger;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const GAIN_MODE: u32 = 0;
const TAP_MODE: u32 = 1;
const LIFE: u32 = 3;

/// "Choose one. You gain 3 life; or tap up to one target creature."
fn optional_target_modes() -> Effect {
    ExtendedEffect::ChooseModes {
        min: 1,
        max: 1,
        modes: vec![
            EffectMode {
                label: "You gain 3 life.".into(),
                effect: Effect::GainLife {
                    amount: Value::Constant(LIFE),
                    player: PlayerSpec::Controller,
                },
            },
            EffectMode {
                label: "Tap up to one target creature.".into(),
                effect: Effect::Tap {
                    target: chosen(0, TargetKind::Creature),
                },
            },
        ],
        raised_max: None,
    }
    .into()
}

fn game_with_trigger() -> GameState {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    on_battlefield(&mut state, BOB, creature(1, 1));
    on_battlefield(&mut state, BOB, creature(2, 2));
    let trigger = PendingTrigger {
        target_optional: true,
        ..pending_trigger(source, ALICE, optional_target_modes())
    };
    state.pending_triggers.push(trigger);
    process_pending_triggers(&mut state);
    state
}

// CR 603.3d, 601.2c: the chosen mode has no target, so the ability goes on
// the stack with no question about targets.
#[test]
fn a_mode_with_no_target_goes_on_the_stack_without_a_target_choice() {
    let mut state = game_with_trigger();

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![GAIN_MODE])).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries().len(), 1);
    assert!(state.pending_triggers.is_empty());
}

// CR 601.2c: the mode with "up to one target" still asks, and may take
// none.
#[test]
fn a_mode_with_an_optional_target_still_asks_for_it() {
    let mut state = game_with_trigger();

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![TAP_MODE])).unwrap();

    let decision = state.pending_decision.as_ref().expect("the target choice");
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseObjects { min: 0, .. }
    ));
}
