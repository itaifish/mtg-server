use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    chosen, cost, on_battlefield, restricted, triggered, vanilla, G, M1, M2, M5, U, W,
};
use super::texts::{
    ABHORRENT_OCULUS_ID, ABHORRENT_OCULUS_TEXT, ELESH_NORN_ID, ELESH_NORN_TEXT,
    FANATIC_OF_RHONAS_ID, FANATIC_OF_RHONAS_TEXT, GEMSTONE_CAVERNS_ID, GEMSTONE_CAVERNS_TEXT,
    TEST_OF_COURAGE_ID, TEST_OF_COURAGE_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility, LUCK_COUNTER};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AdditionalCost, CastingRules, CostComponent, Mode, ModeEffect, Modes};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::extended::{ExtendedCondition, ExtendedTargetKind};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TokenDefinition,
    TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaProduction, ManaType};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const NORN_POWER: i32 = 4;
const NORN_TOUGHNESS: i32 = 7;
const NORN_BONUS: i32 = 2;
const NORN_PENALTY: i32 = -2;
const OCULUS_SIZE: i32 = 5;
const OCULUS_EXILED_CARDS: u32 = 6;
const OCULUS_COST_LABEL: &str = "Exile six cards from your graveyard";
const OCULUS_TRIGGER: &str = "At the beginning of each opponent's upkeep, manifest dread. (Look at the top two cards of your library. Put one onto the battlefield face down as a 2/2 creature and the other into your graveyard. Turn it face up any time for its mana cost if it's a creature card.)";
const FANATIC_POWER: i32 = 1;
const FANATIC_TOUGHNESS: i32 = 4;
/// CR 207.2c (ferocious): a creature with power 4 or greater.
const FEROCIOUS_POWER: i32 = 4;
const FEROCIOUS_MANA: u32 = 4;
/// CR 702.129a: the token is a 4/4 black Zombie.
const ETERNALIZED_SIZE: i32 = 4;
const ZOMBIE: &str = "Zombie";
const ALTER_THE_PAST: &str = "Alter the Past";
const OBLITERATE: &str = "Obliterate the Transwarp Network";
const ALTER_LIFE: u32 = 2;
const ONE_MODE: u32 = 1;
const OBLITERATE_MANA_VALUE: u32 = 3;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        elesh_norn(),
        abhorrent_oculus(),
        gemstone_caverns(),
        fanatic_of_rhonas(),
        test_of_courage(),
    ]
}

fn anthem(controller: ControllerFilter, exclude_source: bool, change: i32) -> StaticAbility {
    StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller,
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source,
        }),
        modification: Modification::ModifyPT {
            power: change,
            toughness: change,
        },
        condition: None,
    }
    .into()
}

fn elesh_norn() -> CardDefinition {
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: ELESH_NORN_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Vigilance, ONE)]),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![
                anthem(ControllerFilter::You, true, NORN_BONUS),
                anthem(ControllerFilter::Opponent, false, NORN_PENALTY),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Elesh Norn, Grand Cenobite",
            ELESH_NORN_ID,
            cost(&[M5, W, W]),
            &[Color::White],
            NORN_POWER,
            NORN_TOUGHNESS,
            &["Phyrexian", "Praetor"],
        )
    }
}

fn abhorrent_oculus() -> CardDefinition {
    let manifest = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::Opponent)],
        AllosaurusEffect::ManifestDread.into(),
        OCULUS_TRIGGER,
    );
    CardDefinition {
        rules_text: ABHORRENT_OCULUS_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        casting: CastingRules {
            additional_costs: vec![AdditionalCost {
                label: OCULUS_COST_LABEL.into(),
                optional: false,
                mana: None,
                components: vec![CostComponent::ExileOtherCardsFromGraveyard(
                    OCULUS_EXILED_CARDS,
                )],
            }],
            ..Default::default()
        },
        abilities: Abilities {
            triggered: on_battlefield(vec![manifest]),
            ..Default::default()
        },
        ..vanilla(
            "Abhorrent Oculus",
            ABHORRENT_OCULUS_ID,
            cost(&[M2, U]),
            &[Color::Blue],
            OCULUS_SIZE,
            OCULUS_SIZE,
            &["Eye"],
        )
    }
}

fn luck() -> Condition {
    Condition::Extended(ExtendedCondition::SourceHasCounter(CounterType::Named(
        LUCK_COUNTER.into(),
    )))
}

/// CR 103.6a: the land may begin the game on the battlefield with a luck
/// counter. Its mana ability is one ability for {C} without the counter and
/// one for each color with it.
fn gemstone_caverns() -> CardDefinition {
    let no_luck = Condition::Extended(ExtendedCondition::Not(Box::new(luck())));
    let mut mana = vec![ActivatedAbility::tap_for(ManaType::Colorless).only_if(no_luck)];
    mana.extend(
        ActivatedAbility::mana_of_any_color(&[AbilityCost::TapSelf])
            .into_iter()
            .map(|ability| ability.only_if(luck())),
    );
    CardDefinition {
        name: "Gemstone Caverns".into(),
        oracle_id: GEMSTONE_CAVERNS_ID.into(),
        card_types: vec![CardType::Land],
        supertypes: vec![Supertype::Legendary],
        rules_text: GEMSTONE_CAVERNS_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(mana),
            ..Default::default()
        },
        casting: CastingRules {
            opening_hand_battlefield: true,
            opening_hand_luck: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn fanatic_mana_abilities() -> Vec<ActivatedAbility> {
    let ferocious = Condition::ControlPermanent(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![Filter::PowerGreaterOrEqual(FEROCIOUS_POWER)],
    });
    vec![
        ActivatedAbility::tap_for(ManaType::Green),
        ActivatedAbility::mana(
            vec![AbilityCost::TapSelf],
            vec![ManaProduction::new(ManaType::Green, FEROCIOUS_MANA)],
        )
        .only_if(ferocious),
    ]
}

/// CR 702.129a: eternalize makes a token copy of the card, except it is a
/// 4/4 black Zombie with no mana cost. The copy keeps the card's mana
/// abilities.
fn eternalized_fanatic() -> TokenDefinition {
    TokenDefinition {
        name: "Fanatic of Rhonas".into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![ZOMBIE.into(), "Snake".into(), "Druid".into()],
        colors: vec![Color::Black],
        power: Some(ETERNALIZED_SIZE),
        toughness: Some(ETERNALIZED_SIZE),
        keywords: BTreeMap::new(),
        abilities: Abilities {
            activated: on_battlefield(fanatic_mana_abilities()),
            ..Default::default()
        },
    }
}

fn fanatic_of_rhonas() -> CardDefinition {
    let eternalize = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2, G, G])), AbilityCost::ExileSelf],
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(eternalized_fanatic())),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
    )
    .only_as_sorcery();
    CardDefinition {
        rules_text: FANATIC_OF_RHONAS_TEXT.into(),
        abilities: Abilities {
            activated: HashMap::from([
                (ZoneType::Battlefield, fanatic_mana_abilities()),
                (ZoneType::Graveyard, vec![eternalize]),
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Fanatic of Rhonas",
            FANATIC_OF_RHONAS_ID,
            cost(&[M1, G]),
            &[Color::Green],
            FANATIC_POWER,
            FANATIC_TOUGHNESS,
            &["Snake", "Druid"],
        )
    }
}

/// CR 700.2: "Choose one".
fn test_of_courage() -> CardDefinition {
    let alter = Mode {
        label: ALTER_THE_PAST.into(),
        effect: ModeEffect::Fixed(Effect::Sequence(vec![
            Effect::Exile {
                target: chosen(
                    0,
                    vec![TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)],
                ),
            },
            Effect::GainLife {
                amount: Value::Constant(ALTER_LIFE),
                player: PlayerSpec::Controller,
            },
        ])),
    };
    let small = |kind| {
        restricted(
            kind,
            ControllerFilter::Any,
            vec![Filter::ManaValueLessOrEqual(OBLITERATE_MANA_VALUE)],
        )
    };
    let obliterate = Mode {
        label: OBLITERATE.into(),
        effect: ModeEffect::Fixed(Effect::Destroy {
            target: chosen(
                0,
                vec![small(TargetKind::Artifact), small(TargetKind::Enchantment)],
            ),
        }),
    };
    CardDefinition {
        name: "Test of Courage".into(),
        oracle_id: TEST_OF_COURAGE_ID.into(),
        mana_cost: Some(cost(&[G])),
        colors: vec![Color::Green],
        card_types: vec![CardType::Instant],
        rules_text: TEST_OF_COURAGE_TEXT.into(),
        casting: CastingRules {
            modes: Some(Modes {
                min: ONE_MODE,
                max: ONE_MODE,
                options: vec![alter, obliterate],
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}
