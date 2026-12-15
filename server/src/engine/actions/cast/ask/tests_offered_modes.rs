use crate::engine::actions::legality::TOO_FEW_MODES;
use crate::engine::actions::tests_support::{
    assert_illegal, chosen, creature, free_spell, in_hand, life, main_phase_game, on_battlefield,
    pass_all, ALICE, BOB,
};
use crate::engine::actions::{cast_spell, resolve_choice};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes};
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const TAP_LABEL: &str = "Tap target creature";
const GAIN_LABEL: &str = "Gain 3 life";
const LIFE_GAINED: u32 = 3;
const STARTING_LIFE: i32 = 20;
const FIRST_OFFERED: u32 = 0;

fn mode(label: &str, effect: Effect) -> Mode {
    Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(effect),
    }
}

fn tap_creature() -> Mode {
    mode(
        TAP_LABEL,
        Effect::Tap {
            target: chosen(0, TargetKind::Creature),
        },
    )
}

fn gain_life() -> Mode {
    mode(
        GAIN_LABEL,
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAINED),
            player: PlayerSpec::Controller,
        },
    )
}

fn modal_spell(options: Vec<Mode>) -> CardDefinition {
    CardDefinition {
        spell_effect: None,
        casting: CastingRules {
            modes: Some(Modes {
                min: 1,
                max: 1,
                options,
            }),
            ..Default::default()
        },
        ..free_spell(
            CardType::Instant,
            Effect::GainLife {
                amount: Value::Constant(0),
                player: PlayerSpec::Controller,
            },
        )
    }
}

fn offered_labels(state: &GameState) -> Vec<String> {
    match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

// CR 700.2a
#[test]
fn a_mode_with_no_legal_target_is_not_offered() {
    let mut state = main_phase_game();
    let spell = in_hand(
        &mut state,
        ALICE,
        modal_spell(vec![tap_creature(), gain_life()]),
    );

    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();
    assert_eq!(offered_labels(&state), vec![GAIN_LABEL.to_string()]);
    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![FIRST_OFFERED]),
    )
    .unwrap();
    pass_all(&mut state).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAINED as i32);
}

#[test]
fn a_mode_with_a_legal_target_is_offered() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, BOB, creature(1, 1));
    let spell = in_hand(
        &mut state,
        ALICE,
        modal_spell(vec![tap_creature(), gain_life()]),
    );

    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();

    assert_eq!(
        offered_labels(&state),
        vec![TAP_LABEL.to_string(), GAIN_LABEL.to_string()]
    );
}

#[test]
fn a_spell_with_too_few_choosable_modes_cannot_be_cast() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, modal_spell(vec![tap_creature()]));

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        TOO_FEW_MODES,
    );
}
