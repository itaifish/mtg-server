use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, enters, filter, on_battlefield, restricted, triggered, vanilla, G, M3,
    M5, R, STAR, U,
};
use super::super::deck_affinity::pay_life_or_tapped;
use super::texts::{
    ALLOSAURUS_RIDER_ID, ALLOSAURUS_RIDER_TEXT, DISCIPLE_OF_FREYALISE_ID,
    DISCIPLE_OF_FREYALISE_TEXT, GARDEN_OF_FREYALISE_TEXT, GHALTA_ID, GHALTA_TEXT,
    HOOTING_MANDRILLS_ID, HOOTING_MANDRILLS_TEXT, URENI_ID, URENI_TEXT, XENAGOS_ID, XENAGOS_TEXT,
};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{ControllerFilter, Selector, TargetKind};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaType};
use crate::game::phases_and_steps::{CombatStep, Phase};

const ONE: u32 = 1;
const GHALTA_SIZE: i32 = 12;
const DISCIPLE_SIZE: i32 = 3;
const GARDEN_LIFE: u32 = 3;
const XENAGOS_POWER: i32 = 6;
const XENAGOS_TOUGHNESS: i32 = 5;
/// CR 700.5: Xenagos is a creature once the devotion reaches seven.
const XENAGOS_DEVOTION: u32 = 7;
const RIDER_EXILED_CARDS: usize = 2;
/// "Allosaurus Rider's power and toughness are each equal to 1 plus ..."
const RIDER_BONUS: i32 = 1;
const URENI_SIZE: i32 = 10;
/// "any number of target creatures and/or planeswalkers": the trigger
/// offers this many target slots.
const URENI_MOST_TARGETS: usize = 4;
const URENI_FEWEST_TARGETS: usize = 0;
const MANDRILLS_SIZE: i32 = 4;
const GHALTA_TRIGGER: &str =
    "When Ghalta enters, put any number of creature cards from your hand onto the battlefield.";
const DISCIPLE_TRIGGER: &str = "When this creature enters, you may sacrifice another creature. If you do, you gain X life and draw X cards, where X is that creature's power.";
const XENAGOS_TRIGGER: &str = "At the beginning of combat on your turn, another target creature you control gains haste and gets +X/+X until end of turn, where X is that creature's power.";
const URENI_TRIGGER: &str = "When Ureni enters, it deals X damage divided as you choose among any number of target creatures and/or planeswalkers your opponents control, where X is the number of lands you control.";
const PROTECTION_FROM_WHITE: &str = "white";
const PROTECTION_FROM_BLACK: &str = "black";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        ghalta(),
        disciple_of_freyalise(),
        xenagos(),
        allosaurus_rider(),
        ureni(),
        hooting_mandrills(),
    ]
}

fn ghalta() -> CardDefinition {
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: GHALTA_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Trample, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters(
                AllosaurusEffect::PutCreaturesFromHand.into(),
                GHALTA_TRIGGER,
            )]),
            ..Default::default()
        },
        ..vanilla(
            "Ghalta, Stampede Tyrant",
            GHALTA_ID,
            cost(&[M5, G, G, G]),
            &[Color::Green],
            GHALTA_SIZE,
            GHALTA_SIZE,
            &["Elder", "Dinosaur"],
        )
    }
}

/// CR 712.1, 712.12: the land face is played in place of casting the front
/// face.
fn garden_of_freyalise() -> CardDefinition {
    CardDefinition {
        name: "Garden of Freyalise".into(),
        oracle_id: DISCIPLE_OF_FREYALISE_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: GARDEN_OF_FREYALISE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Green)]),
            static_abilities: on_battlefield(vec![pay_life_or_tapped(GARDEN_LIFE)]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    }
}

fn disciple_of_freyalise() -> CardDefinition {
    CardDefinition {
        rules_text: DISCIPLE_OF_FREYALISE_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters(
                AllosaurusEffect::MaySacrificeAnotherForPower.into(),
                DISCIPLE_TRIGGER,
            )]),
            ..Default::default()
        },
        back_face: Some(Box::new(garden_of_freyalise())),
        modal: true,
        ..vanilla(
            "Disciple of Freyalise",
            DISCIPLE_OF_FREYALISE_ID,
            cost(&[M3, G, G, G]),
            &[Color::Green],
            DISCIPLE_SIZE,
            DISCIPLE_SIZE,
            &["Elf", "Druid"],
        )
    }
}

fn xenagos() -> CardDefinition {
    let not_a_creature: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Source,
        modification: Modification::SetTypes {
            card_types: Some(vec![CardType::Enchantment]),
            subtypes: Some(vec![]),
            supertypes: None,
        },
        condition: Some(StaticCondition::DevotionBelow {
            colors: vec![Color::Red, Color::Green],
            count: XENAGOS_DEVOTION,
        }),
    }
    .into();
    let another_creature = restricted(
        TargetKind::Creature,
        ControllerFilter::You,
        vec![filter(ExtendedFilter::OtherThanSource)],
    );
    let combat = triggered(
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(CombatStep::BeginningOfCombat),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        AllosaurusEffect::HasteAndPumpByPower {
            target: chosen(0, vec![another_creature]),
        }
        .into(),
        XENAGOS_TRIGGER,
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        card_types: vec![CardType::Enchantment, CardType::Creature],
        rules_text: XENAGOS_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Indestructible, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![combat]),
            static_abilities: on_battlefield(vec![not_a_creature]),
            ..Default::default()
        },
        ..vanilla(
            "Xenagos, God of Revels",
            XENAGOS_ID,
            cost(&[M3, R, G]),
            &[Color::Red, Color::Green],
            XENAGOS_POWER,
            XENAGOS_TOUGHNESS,
            &["God"],
        )
    }
}

/// CR 604.3, 613.4a: its power and toughness are defined in layer 7a.
fn allosaurus_rider() -> CardDefinition {
    let size: StaticAbility = StaticContinuous {
        layer: Layer::PowerToughnessA,
        affected: AffectedSelector::Source,
        modification: Modification::SetPTToCountPlus {
            count: Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![card_type(CardType::Land)],
            },
            bonus: RIDER_BONUS,
        },
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: ALLOSAURUS_RIDER_TEXT.into(),
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::pitch_any_turn(
                vec![Color::Green],
                RIDER_EXILED_CARDS,
            )],
            ..Default::default()
        },
        abilities: Abilities {
            static_abilities: on_battlefield(vec![size]),
            ..Default::default()
        },
        ..vanilla(
            "Allosaurus Rider",
            ALLOSAURUS_RIDER_ID,
            cost(&[M5, G, G]),
            &[Color::Green],
            STAR,
            STAR,
            &["Elf", "Warrior"],
        )
    }
}

fn ureni_trigger() -> TriggeredAbility {
    let opponents = |kind| restricted(kind, ControllerFilter::Opponent, vec![]);
    let targets = (0..URENI_MOST_TARGETS)
        .map(|index| {
            chosen(
                index,
                vec![
                    opponents(TargetKind::Creature),
                    opponents(TargetKind::Planeswalker),
                ],
            )
        })
        .collect();
    TriggeredAbility {
        target_optional: true,
        ..enters(
            RampEffect::UpToTargets {
                fewest: URENI_FEWEST_TARGETS,
                effect: Box::new(AllosaurusEffect::DamageDividedByLands { targets }.into()),
            }
            .into(),
            URENI_TRIGGER,
        )
    }
}

fn ureni() -> CardDefinition {
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: URENI_TEXT.into(),
        keywords: BTreeMap::from([
            (Keyword::Flying, ONE),
            (Keyword::Protection(PROTECTION_FROM_WHITE.into()), ONE),
            (Keyword::Protection(PROTECTION_FROM_BLACK.into()), ONE),
        ]),
        abilities: Abilities {
            triggered: on_battlefield(vec![ureni_trigger()]),
            ..Default::default()
        },
        ..vanilla(
            "Ureni, the Song Unending",
            URENI_ID,
            cost(&[M5, G, U, R]),
            &[Color::Green, Color::Blue, Color::Red],
            URENI_SIZE,
            URENI_SIZE,
            &["Spirit", "Dragon"],
        )
    }
}

fn hooting_mandrills() -> CardDefinition {
    CardDefinition {
        rules_text: HOOTING_MANDRILLS_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Trample, ONE)]),
        casting: CastingRules {
            delve: true,
            ..Default::default()
        },
        ..vanilla(
            "Hooting Mandrills",
            HOOTING_MANDRILLS_ID,
            cost(&[M5, G]),
            &[Color::Green],
            MANDRILLS_SIZE,
            MANDRILLS_SIZE,
            &["Ape"],
        )
    }
}
