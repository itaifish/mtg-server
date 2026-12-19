use super::super::builders::{
    card_type, chosen, cost, instant, sorcery, subtypes, G, M0, M1, M3, U, X,
};
use super::texts::{
    ELDRITCH_EVOLUTION_ID, ELDRITCH_EVOLUTION_TEXT, NEOFORM_ID, NEOFORM_TEXT, NOURISHING_SHOAL_ID,
    NOURISHING_SHOAL_TEXT, PACT_OF_NEGATION_ID, PACT_OF_NEGATION_TEXT, PLANAR_GENESIS_ID,
    PLANAR_GENESIS_TEXT, VEIL_OF_SUMMER_ID, VEIL_OF_SUMMER_TEXT,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AdditionalCost, AlternativeCost, CastingRules, CostComponent};
use crate::game::counter::CounterType;
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::extended::{ExtendedEffect, ExtendedValue, ObjectRef};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::Color;
use crate::game::phases_and_steps::{BeginningStep, Phase};

const SACRIFICED_CREATURES: u32 = 1;
const EVOLUTION_PLUS: u32 = 2;
const NEOFORM_PLUS: u32 = 1;
const GENESIS_LOOK: u32 = 4;
const SHOAL_EXILED_CARDS: usize = 1;
const SACRIFICE_A_CREATURE: &str = "Sacrifice a creature";
const ARCANE: &str = "Arcane";
const PACT_TRIGGER: &str =
    "At the beginning of your next upkeep, pay {3}{U}{U}. If you don't, you lose the game.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        planar_genesis(),
        eldritch_evolution(),
        neoform(),
        veil_of_summer(),
        pact_of_negation(),
        nourishing_shoal(),
    ]
}

/// CR 118.8: "As an additional cost to cast this spell, sacrifice a
/// creature."
fn sacrifice_a_creature() -> CastingRules {
    CastingRules {
        additional_costs: vec![AdditionalCost {
            label: SACRIFICE_A_CREATURE.into(),
            optional: false,
            mana: None,
            components: vec![CostComponent::Sacrifice {
                count: SACRIFICED_CREATURES,
                filters: vec![card_type(CardType::Creature)],
            }],
        }],
        ..Default::default()
    }
}

fn planar_genesis() -> CardDefinition {
    CardDefinition {
        rules_text: PLANAR_GENESIS_TEXT.into(),
        ..instant(
            "Planar Genesis",
            PLANAR_GENESIS_ID,
            cost(&[G, U]),
            &[Color::Green, Color::Blue],
            AllosaurusEffect::LandOrCardFromTop { look: GENESIS_LOOK }.into(),
        )
    }
}

fn eldritch_evolution() -> CardDefinition {
    CardDefinition {
        rules_text: ELDRITCH_EVOLUTION_TEXT.into(),
        casting: sacrifice_a_creature(),
        ..sorcery(
            "Eldritch Evolution",
            ELDRITCH_EVOLUTION_ID,
            cost(&[M1, G, G]),
            &[Color::Green],
            Effect::Sequence(vec![
                AllosaurusEffect::SearchBySacrificedManaValue {
                    plus: EVOLUTION_PLUS,
                    exact: false,
                    counter: None,
                }
                .into(),
                AllosaurusEffect::ExileSourceSpell.into(),
            ]),
        )
    }
}

fn neoform() -> CardDefinition {
    CardDefinition {
        rules_text: NEOFORM_TEXT.into(),
        casting: sacrifice_a_creature(),
        ..sorcery(
            "Neoform",
            NEOFORM_ID,
            cost(&[G, U]),
            &[Color::Green, Color::Blue],
            AllosaurusEffect::SearchBySacrificedManaValue {
                plus: NEOFORM_PLUS,
                exact: true,
                counter: Some(CounterType::plus_one_plus_one()),
            }
            .into(),
        )
    }
}

fn veil_of_summer() -> CardDefinition {
    CardDefinition {
        rules_text: VEIL_OF_SUMMER_TEXT.into(),
        ..instant(
            "Veil of Summer",
            VEIL_OF_SUMMER_ID,
            cost(&[G]),
            &[Color::Green],
            AllosaurusEffect::VeilOfSummer {
                colors: vec![Color::Blue, Color::Black],
            }
            .into(),
        )
    }
}

fn pact_of_negation() -> CardDefinition {
    let upkeep_payment = ExtendedEffect::DelayedTrigger {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        filters: vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        effect: RampEffect::PayManaOrLose {
            cost: cost(&[M3, U, U]),
        }
        .into(),
        description: PACT_TRIGGER.into(),
    };
    CardDefinition {
        rules_text: PACT_OF_NEGATION_TEXT.into(),
        ..instant(
            "Pact of Negation",
            PACT_OF_NEGATION_ID,
            cost(&[M0]),
            &[Color::Blue],
            Effect::Sequence(vec![
                ExtendedEffect::CounterSpell {
                    spell: ObjectRef::Spec(chosen(0, vec![TargetKind::Spell])),
                }
                .into(),
                upkeep_payment.into(),
            ]),
        )
    }
}

/// CR 107.3: cast for its alternative cost, X is the mana value of the
/// exiled card, which is what the second life gain reads.
fn nourishing_shoal() -> CardDefinition {
    CardDefinition {
        subtypes: subtypes(&[ARCANE]),
        rules_text: NOURISHING_SHOAL_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::pitch_any_turn(
                vec![Color::Green],
                SHOAL_EXILED_CARDS,
            )],
            ..Default::default()
        },
        ..instant(
            "Nourishing Shoal",
            NOURISHING_SHOAL_ID,
            cost(&[X, G, G]),
            &[Color::Green],
            Effect::Sequence(vec![
                Effect::GainLife {
                    amount: Value::X,
                    player: PlayerSpec::Controller,
                },
                Effect::GainLife {
                    amount: Value::Extended(ExtendedValue::ManaValueOfExiledCostCards),
                    player: PlayerSpec::Controller,
                },
            ]),
        )
    }
}
