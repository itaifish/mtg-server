use super::tests_support::{
    assert_unimplemented, cast_and_resolve, chosen, creature, life, main_phase_game,
    object_targets, on_battlefield, ALICE,
};
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, Selector, TargetKind, TargetSpec, TokenSource, Value,
};

const STARTING_LIFE: i32 = 20;

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn unimplemented_effects() -> Vec<Effect> {
    vec![
        Effect::ModifyPowerToughness {
            target: TargetSpec::Source,
            power: 1,
            toughness: 1,
        },
        Effect::ForEach {
            selector: Selector::Permanents {
                controller: ControllerFilter::Any,
                filters: vec![],
            },
            effect: Box::new(gain_life()),
        },
        Effect::Custom {
            name: "Shahrazad".into(),
        },
    ]
}

#[test]
fn an_effect_the_engine_cannot_perform_is_an_error_that_names_it() {
    for effect in unimplemented_effects() {
        let mut state = main_phase_game();
        let name = effect.name();

        let result = cast_and_resolve(&mut state, effect, vec![]).map(|_| ());

        assert_unimplemented(result, name);
    }
}

#[test]
fn an_unimplemented_effect_stops_the_sequence_it_is_in() {
    let mut state = main_phase_game();
    let effect = Effect::Sequence(vec![
        Effect::Custom {
            name: "Shahrazad".into(),
        },
        gain_life(),
    ]);

    let result = cast_and_resolve(&mut state, effect, vec![]).map(|_| ());

    assert_unimplemented(result, "Custom");
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn a_token_that_is_a_copy_copies_the_printed_characteristics() {
    let mut state = main_phase_game();
    let original = on_battlefield(&mut state, ALICE, creature(2, 3));
    let effect = Effect::CreateToken {
        token: TokenSource::CopyOf(chosen(0, TargetKind::Creature)),
        count: Value::Constant(1),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, effect, object_targets(&[original])).unwrap();

    let copy = state
        .battlefield
        .iter()
        .copied()
        .find(|id| *id != original)
        .expect("the copy entered the battlefield");
    let card = &state.objects[&copy];
    assert!(card.is_token());
    assert_eq!(card.definition.name, "Test Creature");
    assert_eq!(card.effective_power(), Some(2));
    assert_eq!(card.effective_toughness(), Some(3));
}
