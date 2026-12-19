use super::super::builders::{card_type, chosen, cost, filter, restricted, C, FIRST_TARGET, M1};
use super::super::tokens::eldrazi_scion;
use super::texts::{WARPING_WAIL_ID, WARPING_WAIL_TEXT};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, TargetKind, TokenSource, Value,
};

const ONE_MODE: u32 = 1;
const SMALL: i32 = 1;
const ONE_TOKEN: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![warping_wail()]
}

fn mode(label: &str, effect: Effect) -> Mode {
    Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(effect),
    }
}

fn warping_wail() -> CardDefinition {
    let small_creature = restricted(
        TargetKind::Creature,
        ControllerFilter::Any,
        vec![filter(ExtendedFilter::AnyOf(vec![
            Filter::PowerLessOrEqual(SMALL),
            Filter::ToughnessLessOrEqual(SMALL),
        ]))],
    );
    let sorcery_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![card_type(CardType::Sorcery)],
    );
    let modes = Modes {
        min: ONE_MODE,
        max: ONE_MODE,
        options: vec![
            mode(
                "Exile target creature with power or toughness 1 or less.",
                Effect::Exile {
                    target: chosen(FIRST_TARGET, vec![small_creature]),
                },
            ),
            mode(
                "Counter target sorcery spell.",
                Effect::Counter {
                    target: chosen(FIRST_TARGET, vec![sorcery_spell]),
                },
            ),
            mode(
                "Create a 1/1 colorless Eldrazi Scion creature token. It has \"Sacrifice this \
                 token: Add {C}.\"",
                Effect::CreateToken {
                    token: TokenSource::Defined(Box::new(eldrazi_scion())),
                    count: Value::Constant(ONE_TOKEN),
                    player: PlayerSpec::Controller,
                },
            ),
        ],
    };
    CardDefinition {
        name: "Warping Wail".into(),
        oracle_id: WARPING_WAIL_ID.into(),
        mana_cost: Some(cost(&[M1, C])),
        card_types: vec![CardType::Instant],
        rules_text: WARPING_WAIL_TEXT.into(),
        casting: CastingRules {
            modes: Some(modes),
            ..Default::default()
        },
        ..Default::default()
    }
}
