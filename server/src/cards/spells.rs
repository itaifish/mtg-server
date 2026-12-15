use super::builders::{cost, instant, on_battlefield, subtypes, FIRST_TARGET, M1, M2, R, W};
use crate::game::ability::{Abilities, StaticAbility, MOUNTAIN};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes, TargetLimit};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, StaticContinuous,
};
use crate::game::effect::extended::{ExtendedEffect, ExtendedTargetKind, ExtendedValue};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::mana::{Color, ManaCost, ManaSymbol};

mod hate;

use hate::{
    celestial_purge, chalice_of_the_void, high_noon, orims_chant, prismatic_ending, rest_in_peace,
    torpor_orb, trinisphere,
};

mod eldrazi;

use eldrazi::{all_is_dust, kozileks_command};

const PHYREXIAN_BLACK: ManaSymbol = ManaSymbol::Phyrexian(Color::Black);

pub(super) const CHARGE: &str = "charge";
const GALVANIC_ENERGY: u32 = 3;
const THRABEN_DAMAGE_PER_CREATURE: u32 = 2;
const DISMEMBER_CHANGE: i32 = -5;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        blood_moon(),
        galvanic_discharge(),
        thraben_charm(),
        chalice_of_the_void(),
        trinisphere(),
        dismember(),
        all_is_dust(),
        kozileks_command(),
        rest_in_peace(),
        celestial_purge(),
        prismatic_ending(),
        orims_chant(),
        high_noon(),
        torpor_orb(),
    ]
}

fn card(
    card_type: CardType,
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
    colors: &[Color],
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(mana_cost),
        colors: colors.to_vec(),
        card_types: vec![card_type],
        ..Default::default()
    }
}

fn chosen(index: usize, kinds: Vec<TargetKind>) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: kinds,
    }
}

fn restricted(kind: TargetKind, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller: ControllerFilter::Any,
        filters,
    })
}

fn mode(label: &str, effect: Effect) -> Mode {
    Mode {
        label: label.into(),
        effect: ModeEffect::Fixed(effect),
    }
}

fn statics(abilities: Vec<StaticAbility>) -> Abilities {
    Abilities {
        static_abilities: on_battlefield(abilities),
        ..Default::default()
    }
}

/// CR 305.7: nonbasic lands lose their land types and the abilities of
/// their rules text, and are Mountains.
fn blood_moon() -> CardDefinition {
    let nonbasic_lands = AffectedFilter {
        controller: ControllerFilter::Any,
        card_types: vec![CardType::Land],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![Supertype::Basic],
        exclude_source: false,
    };
    let are_mountains: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(nonbasic_lands),
        modification: Modification::SetLandTypes(subtypes(&[MOUNTAIN])),
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: "Nonbasic lands are Mountains.".into(),
        abilities: statics(vec![are_mountains]),
        ..card(
            CardType::Enchantment,
            "Blood Moon",
            "94fac5fe-97d5-4c12-a80c-8efff9d853ae",
            cost(&[M2, R]),
            &[Color::Red],
        )
    }
}

fn galvanic_discharge() -> CardDefinition {
    let damage = Effect::DealDamage {
        amount: Value::XValue,
        target: chosen(
            FIRST_TARGET,
            vec![TargetKind::Creature, TargetKind::Planeswalker],
        ),
    };
    CardDefinition {
        rules_text: "Choose target creature or planeswalker. You get {E}{E}{E}, then you may \
                     pay any amount of {E}. Galvanic Discharge deals that much damage to that \
                     permanent."
            .into(),
        ..instant(
            "Galvanic Discharge",
            "ef0f06f1-3991-4897-bf62-d4cab7ec79a0",
            cost(&[R]),
            &[Color::Red],
            Effect::Sequence(vec![
                Effect::GainEnergy {
                    amount: Value::Constant(GALVANIC_ENERGY),
                    player: PlayerSpec::Controller,
                },
                ExtendedEffect::PayAnyAmountOfEnergy { then: damage }.into(),
            ]),
        )
    }
}

fn thraben_charm() -> CardDefinition {
    let creatures_you_control = Value::Count(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    });
    let modes = Modes {
        min: 1,
        max: 1,
        options: vec![
            mode(
                "Thraben Charm deals damage equal to twice the number of creatures you control \
                 to target creature.",
                Effect::DealDamage {
                    amount: Value::Extended(ExtendedValue::Times {
                        factor: THRABEN_DAMAGE_PER_CREATURE,
                        value: Box::new(creatures_you_control),
                    }),
                    target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
                },
            ),
            mode(
                "Destroy target enchantment.",
                Effect::Destroy {
                    target: chosen(FIRST_TARGET, vec![TargetKind::Enchantment]),
                },
            ),
            Mode {
                label: "Exile any number of target players' graveyards.".into(),
                effect: ModeEffect::PerTarget {
                    limit: TargetLimit::Any,
                    effect: ExtendedEffect::ExileGraveyard {
                        player: PlayerSpec::TargetPlayer(FIRST_TARGET),
                    }
                    .into(),
                },
            },
        ],
    };
    CardDefinition {
        rules_text:
            "Choose one \u{2014}\n• Thraben Charm deals damage equal to twice the number of \
                     creatures you control to target creature.\n• Destroy target enchantment.\n• \
                     Exile any number of target players' graveyards."
                .into(),
        casting: CastingRules {
            modes: Some(modes),
            ..Default::default()
        },
        ..card(
            CardType::Instant,
            "Thraben Charm",
            "7eccd10d-f224-4467-af25-f2b768993f9f",
            cost(&[M1, W]),
            &[Color::White],
        )
    }
}

/// CR 107.4f: each {B/P} is paid with {B} or with 2 life.
fn dismember() -> CardDefinition {
    CardDefinition {
        rules_text: "Target creature gets -5/-5 until end of turn.".into(),
        ..instant(
            "Dismember",
            "fd74f8eb-0253-42dd-8277-186d4934da38",
            cost(&[M1, PHYREXIAN_BLACK, PHYREXIAN_BLACK]),
            &[Color::Black],
            Effect::ModifyPowerToughness {
                target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
                power: DISMEMBER_CHANGE,
                toughness: DISMEMBER_CHANGE,
            },
        )
    }
}
