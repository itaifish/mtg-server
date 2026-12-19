use super::effect_label::effect_label;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{Effect, PlayerSpec, Selector, TargetSpec, Value};

const MILLED: u32 = 2;

fn for_target_controller(first: Effect, then: Effect) -> Effect {
    ControlEffect::ForTargetController {
        target: TargetSpec::Source,
        first: Box::new(first),
        then: Box::new(then),
        power_as_x: false,
    }
    .into()
}

#[test]
fn the_controller_of_an_exiled_target_gains_life() {
    let effect = for_target_controller(
        Effect::Exile {
            target: TargetSpec::Source,
        },
        Effect::GainLife {
            amount: Value::X,
            player: PlayerSpec::Controller,
        },
    );

    assert_eq!(
        effect_label(&effect),
        "Exile the target, then its controller gains life"
    );
}

#[test]
fn a_follow_up_with_no_fixed_words_is_written_as_its_sentence() {
    let effect = for_target_controller(
        Effect::Destroy {
            target: TargetSpec::Source,
        },
        Effect::Mill {
            count: Value::Constant(MILLED),
            player: PlayerSpec::Controller,
        },
    );

    assert_eq!(
        effect_label(&effect),
        "Destroy the target, then its controller: mill two cards"
    );
}

#[test]
fn a_graveyard_effect_names_whose_graveyard_it_exiles() {
    let effect: Effect = ExtendedEffect::ExileGraveyard {
        player: PlayerSpec::Each,
    }
    .into();

    assert_eq!(effect_label(&effect), "Exile each player's graveyard");
}

#[test]
fn an_effect_without_a_sentence_is_named_in_plain_words() {
    let effect = Effect::ForEach {
        selector: Selector::Players { filters: vec![] },
        effect: Box::new(Effect::Sequence(vec![])),
    };

    assert_eq!(effect_label(&effect), "For each");
}
