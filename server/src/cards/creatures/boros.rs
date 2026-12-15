use super::super::builders::{cost, on_battlefield, subtypes, vanilla, FIRST_TARGET, M1, M2, R, W};
use super::super::tokens;
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{CastWindow, Duration, Layer, Modification, RuleAbility};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    EffectMode, ExtendedCondition, ExtendedEffect, ExtendedFilter, PlayerCost, PlayerRef,
};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec,
    Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::phases_and_steps::{EndingStep, Phase};

use super::{
    chosen, create_token, creature_token, enters_battlefield, filter, keywords, restricted,
    this_attacks, this_enters, triggered, ONE,
};

const GUIDE_ENERGY_COST: u32 = 3;
const GUIDE_COUNTERS: u32 = 2;
const MOBILIZE_COUNT: u32 = 2;
const KIRK_MODES_WITH_CARDS_IN_HAND: u32 = 1;
const ANGEL: &str = "Angel";

/// "Put two +1/+1 counters and a flying counter on target attacking
/// creature. It becomes an Angel in addition to its other types."
fn guide_of_souls_reward() -> Effect {
    let attacking_creature = || {
        chosen(
            FIRST_TARGET,
            restricted(
                TargetKind::Creature,
                ControllerFilter::Any,
                vec![filter(ExtendedFilter::Attacking)],
            ),
        )
    };
    // CR 613.1d: it is an Angel while it stays on the battlefield.
    let becomes_an_angel = ExtendedEffect::Continuous {
        target: attacking_creature(),
        layer: Layer::Type,
        modification: Modification::AddTypes {
            card_types: vec![],
            subtypes: subtypes(&[ANGEL]),
            supertypes: vec![],
        },
        duration: Duration::Indefinite,
    };
    Effect::Sequence(vec![
        Effect::AddCounters {
            target: attacking_creature(),
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(GUIDE_COUNTERS),
        },
        Effect::AddCounters {
            target: attacking_creature(),
            counter: CounterType::Flying,
            count: ONE,
        },
        becomes_an_angel.into(),
    ])
}

pub(super) fn guide_of_souls() -> CardDefinition {
    let when_you_do = guide_of_souls_reward();
    let triggered = on_battlefield(vec![
        triggered(
            enters_battlefield(),
            vec![
                TriggerFilter::ObjectMatches(vec![filter(ExtendedFilter::CardType(
                    CardType::Creature,
                ))]),
                TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
                TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            ],
            Effect::Sequence(vec![
                Effect::GainLife {
                    amount: ONE,
                    player: PlayerSpec::Controller,
                },
                Effect::GainEnergy {
                    amount: ONE,
                    player: PlayerSpec::Controller,
                },
            ]),
            "Whenever another creature you control enters, you gain 1 life and get {E}.",
        ),
        triggered(
            TriggerEvent::Attacks,
            vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
            ExtendedEffect::MayPay {
                cost: PlayerCost::Energy(GUIDE_ENERGY_COST),
                then: when_you_do,
                description: "When you do, put two +1/+1 counters and a flying counter on target \
                              attacking creature. It becomes an Angel in addition to its other \
                              types."
                    .into(),
            }
            .into(),
            "Whenever you attack, you may pay {E}{E}{E}.",
        ),
    ]);
    CardDefinition {
        rules_text: "Whenever another creature you control enters, you gain 1 life and get {E}.\n\
                     Whenever you attack, you may pay {E}{E}{E}. When you do, put two +1/+1 \
                     counters and a flying counter on target attacking creature. It becomes an \
                     Angel in addition to its other types."
            .into(),
        abilities: Abilities {
            triggered,
            ..Default::default()
        },
        ..vanilla(
            "Guide of Souls",
            "b304ac72-7f40-40de-b8d6-6392909b6029",
            cost(&[W]),
            &[Color::White],
            1,
            2,
            &["Human", "Cleric"],
        )
    }
}

pub(super) fn voice_of_victory() -> CardDefinition {
    let no_spells_on_your_turn: StaticAbility = RuleAbility::CantCastSpells {
        who: TriggerPlayerRef::Opponent,
        window: CastWindow::DuringYourTurn,
    }
    .into();
    CardDefinition {
        rules_text: "Mobilize 2\nYour opponents can't cast spells during your turn.".into(),
        keywords: keywords(&[Keyword::Mobilize]),
        abilities: Abilities {
            triggered: on_battlefield(vec![this_attacks(
                ExtendedEffect::Mobilize {
                    count: MOBILIZE_COUNT,
                }
                .into(),
                "Mobilize 2",
            )]),
            static_abilities: on_battlefield(vec![no_spells_on_your_turn]),
            ..Default::default()
        },
        ..vanilla(
            "Voice of Victory",
            "b12cbda1-ac09-49eb-96b3-a4df27bc37ea",
            cost(&[M1, W]),
            &[Color::White],
            1,
            3,
            &["Human", "Bard"],
        )
    }
}

pub(super) fn ragavan_nimble_pilferer() -> CardDefinition {
    let pilfer = triggered(
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsSelf,
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
        ],
        Effect::Sequence(vec![
            create_token(tokens::treasure(), ONE, PlayerSpec::Controller),
            ExtendedEffect::ExileTopOfLibrary {
                player: PlayerRef::EventPlayer,
                count: 1,
                may_cast: true,
            }
            .into(),
        ]),
        "Whenever Ragavan deals combat damage to a player, create a Treasure token and exile the \
         top card of that player's library. Until end of turn, you may cast that card.",
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: "Whenever Ragavan deals combat damage to a player, create a Treasure token \
                     and exile the top card of that player's library. Until end of turn, you may \
                     cast that card.\nDash {1}{R}"
            .into(),
        keywords: keywords(&[Keyword::Dash]),
        abilities: Abilities {
            triggered: on_battlefield(vec![pilfer]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::dash(cost(&[M1, R]))],
            ..Default::default()
        },
        ..vanilla(
            "Ragavan, Nimble Pilferer",
            "37108cd4-bbab-4ce3-9ed6-f60e8422e703",
            cost(&[R]),
            &[Color::Red],
            2,
            1,
            &["Monkey", "Pirate"],
        )
    }
}

/// CR 700.2: "Choose one. If you have no cards in hand, choose one or more
/// instead." The modes are chosen as the ability resolves.
fn kirk_modes() -> Effect {
    let modes = vec![
        EffectMode {
            label: "Discard a card, then draw a card.".into(),
            effect: Effect::Sequence(vec![
                Effect::Discard {
                    count: ONE,
                    player: PlayerSpec::Controller,
                },
                Effect::DrawCards {
                    count: ONE,
                    player: PlayerSpec::Controller,
                },
            ]),
        },
        EffectMode {
            label: "Create a 1/1 red Officer creature token.".into(),
            effect: create_token(
                creature_token("Officer", Some(Color::Red), 1, 1),
                ONE,
                PlayerSpec::Controller,
            ),
        },
        EffectMode {
            label: "Creatures you control get +1/+0 until end of turn.".into(),
            effect: ExtendedEffect::Continuous {
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::You,
                    filters: vec![],
                }),
                layer: Layer::PowerToughnessC,
                modification: Modification::ModifyPT {
                    power: 1,
                    toughness: 0,
                },
                duration: Duration::UntilEndOfTurn,
            }
            .into(),
        },
    ];
    let choose = |max: u32| -> Effect {
        ExtendedEffect::ChooseModes {
            min: 1,
            max,
            modes: modes.clone(),
        }
        .into()
    };
    let every_mode = u32::try_from(modes.len()).unwrap_or(u32::MAX);
    Effect::Conditional {
        condition: Condition::Extended(ExtendedCondition::HandEmpty),
        then_effect: Box::new(choose(every_mode)),
        else_effect: Some(Box::new(choose(KIRK_MODES_WITH_CARDS_IN_HAND))),
    }
}

pub(super) fn captain_james_t_kirk() -> CardDefinition {
    const DESCRIPTION: &str = "Whenever Captain Kirk enters or attacks, choose one. If you have \
                               no cards in hand, choose one or more instead.";
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: format!(
            "{DESCRIPTION}\n• Discard a card, then draw a card.\n• Create a 1/1 red Officer \
             creature token.\n• Creatures you control get +1/+0 until end of turn."
        ),
        abilities: Abilities {
            triggered: on_battlefield(vec![
                this_enters(kirk_modes(), DESCRIPTION),
                this_attacks(kirk_modes(), DESCRIPTION),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Captain James T. Kirk",
            "19edde54-153f-46b8-8a8d-a20fdef0667f",
            cost(&[M2, R]),
            &[Color::Red],
            2,
            2,
            &["Human", "Officer"],
        )
    }
}

// CR 702.131c: the city's blessing is a permanent designation.
pub(super) fn ocelot_pride() -> CardDefinition {
    let end_step = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![
            TriggerFilter::PlayerIs(TriggerPlayerRef::You),
            TriggerFilter::InterveningIf(Condition::Extended(
                ExtendedCondition::GainedLifeThisTurn,
            )),
        ],
        Effect::Sequence(vec![
            create_token(
                creature_token("Cat", Some(Color::White), 1, 1),
                ONE,
                PlayerSpec::Controller,
            ),
            Effect::Conditional {
                condition: Condition::Extended(ExtendedCondition::HasCityBlessing),
                then_effect: Box::new(
                    ExtendedEffect::CreateTokenCopies {
                        selector: Selector::Permanents {
                            controller: ControllerFilter::You,
                            filters: vec![
                                Filter::Extended(ExtendedFilter::Token),
                                Filter::Extended(ExtendedFilter::EnteredThisTurn),
                            ],
                        },
                    }
                    .into(),
                ),
                else_effect: None,
            },
        ]),
        "At the beginning of your end step, if you gained life this turn, create a 1/1 white Cat \
         creature token. Then if you have the city's blessing, for each token you control that \
         entered this turn, create a token that's a copy of it.",
    );
    CardDefinition {
        rules_text: "First strike, lifelink\nAscend\nAt the beginning of your end step, if you \
                     gained life this turn, create a 1/1 white Cat creature token. Then if you \
                     have the city's blessing, for each token you control that entered this \
                     turn, create a token that's a copy of it."
            .into(),
        keywords: keywords(&[Keyword::FirstStrike, Keyword::Lifelink, Keyword::Ascend]),
        abilities: Abilities {
            triggered: on_battlefield(vec![end_step]),
            ..Default::default()
        },
        ..vanilla(
            "Ocelot Pride",
            "b4ce2c8f-a19c-461e-8a2e-0ec2bd3ebca3",
            cost(&[W]),
            &[Color::White],
            1,
            1,
            &["Cat"],
        )
    }
}
