use super::super::builders::{cost, instant, sorcery, FIRST_TARGET, G, M0, M2, M3, R, X};
use super::texts::*;
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, LibraryFilter, Selector, TargetKind, TargetSpec,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::{Color, ManaSymbol};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const FIRESPOUT_DAMAGE: u32 = 3;
/// Force of Vigor: "up to two target artifacts and/or enchantments".
const VIGOR_FEWEST: usize = 0;
const VIGOR_SECOND_TARGET: usize = 1;
const ISLAND: &str = "Island";
const PACT_TRIGGER: &str =
    "At the beginning of your next upkeep, pay {2}{G}{G}. If you don't, you lose the game.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        scapeshift(),
        summoners_pact(),
        green_suns_zenith(),
        force_of_vigor(),
        boil(),
        firespout(),
    ]
}

fn green_creature() -> LibraryFilter {
    LibraryFilter {
        card_types: vec![CardType::Creature],
        colors: vec![Color::Green],
        ..Default::default()
    }
}

fn scapeshift() -> CardDefinition {
    CardDefinition {
        rules_text: SCAPESHIFT_TEXT.into(),
        ..sorcery(
            "Scapeshift",
            SCAPESHIFT_ID,
            cost(&[M2, G, G]),
            &[Color::Green],
            RampEffect::SacrificeLandsThenSearch.into(),
        )
    }
}

/// CR 204.1: the color indicator makes the card green.
fn summoners_pact() -> CardDefinition {
    let upkeep_payment = ExtendedEffect::DelayedTrigger {
        trigger: TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        filters: vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        effect: RampEffect::PayManaOrLose {
            cost: cost(&[M2, G, G]),
        }
        .into(),
        description: PACT_TRIGGER.into(),
    };
    CardDefinition {
        rules_text: SUMMONER_S_PACT_TEXT.into(),
        ..instant(
            "Summoner's Pact",
            SUMMONER_S_PACT_ID,
            cost(&[M0]),
            &[Color::Green],
            Effect::Sequence(vec![
                Effect::SearchLibrary {
                    filter: green_creature(),
                    destination: ZoneType::Hand,
                    count: ONE,
                    reveal: true,
                    tapped: false,
                    shuffle: true,
                },
                upkeep_payment.into(),
            ]),
        )
    }
}

fn green_suns_zenith() -> CardDefinition {
    CardDefinition {
        rules_text: GREEN_SUN_S_ZENITH_TEXT.into(),
        ..sorcery(
            "Green Sun's Zenith",
            GREEN_SUN_S_ZENITH_ID,
            cost(&[X, G]),
            &[Color::Green],
            Effect::Sequence(vec![
                RampEffect::SearchWithManaValueAtMostX {
                    filter: green_creature(),
                }
                .into(),
                RampEffect::ShuffleSourceIntoLibrary.into(),
            ]),
        )
    }
}

fn force_of_vigor() -> CardDefinition {
    let artifact_or_enchantment = |index| TargetSpec::Chosen {
        index,
        valid_kinds: vec![TargetKind::Artifact, TargetKind::Enchantment],
    };
    CardDefinition {
        rules_text: FORCE_OF_VIGOR_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::pitch(vec![Color::Green])],
            ..Default::default()
        },
        ..instant(
            "Force of Vigor",
            FORCE_OF_VIGOR_ID,
            cost(&[M2, G, G]),
            &[Color::Green],
            RampEffect::UpToTargets {
                fewest: VIGOR_FEWEST,
                effect: Box::new(Effect::Sequence(vec![
                    Effect::Destroy {
                        target: artifact_or_enchantment(FIRST_TARGET),
                    },
                    Effect::Destroy {
                        target: artifact_or_enchantment(VIGOR_SECOND_TARGET),
                    },
                ])),
            }
            .into(),
        )
    }
}

fn boil() -> CardDefinition {
    CardDefinition {
        rules_text: BOIL_TEXT.into(),
        ..instant(
            "Boil",
            BOIL_ID,
            cost(&[M3, R]),
            &[Color::Red],
            Effect::Destroy {
                target: TargetSpec::Each(Selector::Permanents {
                    controller: ControllerFilter::Any,
                    filters: vec![Filter::HasSubtype(ISLAND.into())],
                }),
            },
        )
    }
}

/// The ruling of 2016-06-08: it checks on resolution which colors of mana
/// paid its total cost.
fn firespout() -> CardDefinition {
    let damage = |color, flying| -> Effect {
        RampEffect::IfColorSpent {
            color,
            effect: Box::new(
                RampEffect::DamageEachCreature {
                    amount: FIRESPOUT_DAMAGE,
                    flying,
                }
                .into(),
            ),
        }
        .into()
    };
    CardDefinition {
        rules_text: FIRESPOUT_TEXT.into(),
        ..sorcery(
            "Firespout",
            FIRESPOUT_ID,
            cost(&[M2, ManaSymbol::Hybrid(Color::Red, Color::Green)]),
            &[Color::Red, Color::Green],
            Effect::Sequence(vec![damage(Color::Red, false), damage(Color::Green, true)]),
        )
    }
}
