use super::super::builders::{
    any_target, chosen, cost, instant, restricted, sorcery, subtypes, FIRST_TARGET, M2, R,
};
use super::super::deck_living_end::spells::suspend;
use super::texts::{
    BOLTWAVE_ID, BOLTWAVE_TEXT, LAVA_SPIKE_ID, LAVA_SPIKE_TEXT, RIFT_BOLT_ID, RIFT_BOLT_TEXT,
    SEARING_BLAZE_ID, SEARING_BLAZE_TEXT, SKEWER_THE_CRITICS_ID, SKEWER_THE_CRITICS_TEXT,
};
use crate::game::card::CardDefinition;
use crate::game::casting::CastingRules;
use crate::game::effect::burn::BurnEffect;
use crate::game::effect::extended::{
    ExtendedCondition, ExtendedEffect, ExtendedTargetKind, ExtendedValue,
};
use crate::game::effect::{Condition, ControllerFilter, Effect, PlayerSpec, TargetKind, Value};
use crate::game::mana::Color;

const SPELL_DAMAGE: u32 = 3;
const BLAZE_DAMAGE: u32 = 1;
const BLAZE_LANDFALL_DAMAGE: u32 = 3;
const BLAZE_CREATURE_TARGET: usize = 1;
const RIFT_BOLT_TIME_COUNTERS: u32 = 1;
/// CR 702.137a: the spectacle cost {R} is paid in place of the mana cost
/// {2}{R}. The engine takes the difference off the mana cost.
const SPECTACLE_SAVING: u32 = 2;
const ARCANE: &str = "Arcane";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        lava_spike(),
        boltwave(),
        rift_bolt(),
        skewer_the_critics(),
        searing_blaze(),
    ]
}

fn three_to_any_target() -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(SPELL_DAMAGE),
        target: chosen(FIRST_TARGET, any_target()),
    }
}

fn lava_spike() -> CardDefinition {
    CardDefinition {
        rules_text: LAVA_SPIKE_TEXT.into(),
        subtypes: subtypes(&[ARCANE]),
        ..sorcery(
            "Lava Spike",
            LAVA_SPIKE_ID,
            cost(&[R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(SPELL_DAMAGE),
                target: chosen(
                    FIRST_TARGET,
                    vec![TargetKind::Player, TargetKind::Planeswalker],
                ),
            },
        )
    }
}

fn boltwave() -> CardDefinition {
    CardDefinition {
        rules_text: BOLTWAVE_TEXT.into(),
        ..sorcery(
            "Boltwave",
            BOLTWAVE_ID,
            cost(&[R]),
            &[Color::Red],
            ExtendedEffect::DamagePlayers {
                amount: Value::Constant(SPELL_DAMAGE),
                player: PlayerSpec::Opponent,
            }
            .into(),
        )
    }
}

/// CR 702.62a
fn rift_bolt() -> CardDefinition {
    CardDefinition {
        rules_text: RIFT_BOLT_TEXT.into(),
        abilities: suspend(RIFT_BOLT_TIME_COUNTERS, cost(&[R])),
        ..sorcery(
            "Rift Bolt",
            RIFT_BOLT_ID,
            cost(&[M2, R]),
            &[Color::Red],
            three_to_any_target(),
        )
    }
}

/// CR 702.137a, 118.9: spectacle is an alternative cost that may be paid
/// if an opponent lost life this turn. The engine has no cast way for it
/// and lowers the mana cost by `SPECTACLE_SAVING` in that turn.
fn skewer_the_critics() -> CardDefinition {
    CardDefinition {
        rules_text: SKEWER_THE_CRITICS_TEXT.into(),
        casting: CastingRules {
            generic_reduction: Some(Value::Extended(ExtendedValue::Times {
                factor: SPECTACLE_SAVING,
                value: Box::new(Value::Extended(ExtendedValue::OpponentsWhoLostLifeThisTurn)),
            })),
            ..Default::default()
        },
        ..sorcery(
            "Skewer the Critics",
            SKEWER_THE_CRITICS_ID,
            cost(&[M2, R]),
            &[Color::Red],
            three_to_any_target(),
        )
    }
}

/// CR 207.2c (landfall), 608.2b: each target is dealt damage if it is
/// still legal. The targets are an opponent or a planeswalker an opponent
/// controls, and a creature an opponent controls. As the spell resolves,
/// the creature is legal only if the first target's player controls it.
fn searing_blaze() -> CardDefinition {
    let player_or_planeswalker = || {
        chosen(
            FIRST_TARGET,
            vec![
                TargetKind::Extended(ExtendedTargetKind::Opponent),
                restricted(TargetKind::Planeswalker, ControllerFilter::Opponent, vec![]),
            ],
        )
    };
    let creature = || {
        chosen(
            BLAZE_CREATURE_TARGET,
            vec![restricted(
                TargetKind::Creature,
                ControllerFilter::Opponent,
                vec![],
            )],
        )
    };
    let both = |amount: u32| {
        Effect::Sequence(vec![
            Effect::DealDamage {
                amount: Value::Constant(amount),
                target: player_or_planeswalker(),
            },
            BurnEffect::DamageCreatureOf {
                amount,
                creature: creature(),
                of_target: FIRST_TARGET,
            }
            .into(),
        ])
    };
    CardDefinition {
        rules_text: SEARING_BLAZE_TEXT.into(),
        ..instant(
            "Searing Blaze",
            SEARING_BLAZE_ID,
            cost(&[R, R]),
            &[Color::Red],
            Effect::Conditional {
                condition: Condition::Extended(ExtendedCondition::LandEnteredThisTurn),
                then_effect: Box::new(both(BLAZE_LANDFALL_DAMAGE)),
                else_effect: Some(Box::new(both(BLAZE_DAMAGE))),
            },
        )
    }
}
