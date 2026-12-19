use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    card_type, chosen, cost, enters, filter, not, on_battlefield, restricted, statics, subtypes,
    triggered, vanilla, B, FIRST_TARGET, G, M1, M2, W,
};
use super::super::tokens;
use super::texts::{
    APPARITION_ID, APPARITION_TEXT, BOROMIR_ID, BOROMIR_TEXT, GADDOCK_TEEG_ID, GADDOCK_TEEG_TEXT,
    GRIST_ID, GRIST_TEXT,
};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{
    AffectedSelector, ControlRule, Duration, Layer, Modification, RuleAbility, StaticContinuous,
};
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectRef};
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec, TokenDefinition,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const INSECT: &str = "Insect";
const INSECT_SIZE: i32 = 1;
const TEEG_MANA_VALUE: u32 = 4;
const GRIST_LOYALTY: u32 = 3;
const GRIST_INSECT: i32 = 1;
const GRIST_SACRIFICE: i32 = -2;
const GRIST_DRAIN: i32 = -5;
const APPARITION_MANA_VALUE: u32 = 4;
/// CR 113.6: the zones in which "isn't on the battlefield" holds.
const OFF_BATTLEFIELD: [ZoneType; 5] = [
    ZoneType::Library,
    ZoneType::Hand,
    ZoneType::Graveyard,
    ZoneType::Exile,
    ZoneType::Stack,
];
const BOROMIR_COUNTER: &str =
    "Whenever an opponent casts a spell, if no mana was spent to cast it, counter that spell.";
const GRIST_DESTROY: &str = "When you do, destroy target creature or planeswalker.";
const APPARITION_ENTERS: &str = "When this creature enters, exile up to one target nonland, nontoken permanent you don't control with mana value 4 or less.";
const APPARITION_LEAVES: &str = "When this creature leaves the battlefield, the exiled card's owner creates an X/X blue Illusion creature token, where X is the mana value of the exiled card.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![boromir(), gaddock_teeg(), grist(), skyclave_apparition()]
}

/// CR 601.2h: the first ability reads how much mana was spent on the spell.
/// CR 701.54a: the Ring tempts the player after the creatures gain
/// indestructible.
fn boromir() -> CardDefinition {
    let counter_free_spells = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent),
            TriggerFilter::NoManaSpent,
        ],
        ExtendedEffect::CounterSpell {
            spell: ObjectRef::EventObject,
        }
        .into(),
        BOROMIR_COUNTER,
    );
    let protect = ActivatedAbility::on_stack(
        vec![AbilityCost::SacrificeSelf],
        Effect::Sequence(vec![
            ExtendedEffect::Continuous {
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::You,
                    filters: vec![],
                }),
                layer: Layer::Ability,
                modification: Modification::AddKeyword(Keyword::Indestructible),
                duration: Duration::UntilEndOfTurn,
            }
            .into(),
            ToolboxEffect::RingTemptsYou.into(),
        ]),
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: BOROMIR_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Vigilance, ONE)]),
        abilities: Abilities {
            activated: on_battlefield(vec![protect]),
            triggered: on_battlefield(vec![counter_free_spells]),
            ..Default::default()
        },
        ..vanilla(
            "Boromir, Warden of the Tower",
            BOROMIR_ID,
            cost(&[M2, W]),
            &[Color::White],
            3,
            3,
            &["Human", "Soldier"],
        )
    }
}

fn gaddock_teeg() -> CardDefinition {
    let rules: Vec<StaticAbility> = vec![
        RuleAbility::from(
            ControlRule::NoncreatureSpellsWithManaValueAtLeastCantBeCast(TEEG_MANA_VALUE),
        )
        .into(),
        RuleAbility::from(ControlRule::NoncreatureSpellsWithXCantBeCast).into(),
    ];
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: GADDOCK_TEEG_TEXT.into(),
        abilities: statics(rules),
        ..vanilla(
            "Gaddock Teeg",
            GADDOCK_TEEG_ID,
            cost(&[G, W]),
            &[Color::Green, Color::White],
            2,
            2,
            &["Kithkin", "Advisor"],
        )
    }
}

fn insect() -> TokenDefinition {
    TokenDefinition {
        name: INSECT.into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&[INSECT]),
        colors: vec![Color::Black, Color::Green],
        power: Some(INSECT_SIZE),
        toughness: Some(INSECT_SIZE),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

/// CR 113.6: the first ability functions in every zone but the
/// battlefield, where Grist is only a planeswalker.
fn grist() -> CardDefinition {
    let as_creature: Vec<StaticAbility> = vec![
        StaticContinuous {
            layer: Layer::Type,
            affected: AffectedSelector::Source,
            modification: Modification::AddTypes {
                card_types: vec![CardType::Creature],
                subtypes: subtypes(&[INSECT]),
                supertypes: vec![],
            },
            condition: None,
        }
        .into(),
        StaticContinuous {
            layer: Layer::PowerToughnessB,
            affected: AffectedSelector::Source,
            modification: Modification::SetPT {
                power: INSECT_SIZE,
                toughness: INSECT_SIZE,
            },
            condition: None,
        }
        .into(),
    ];
    let insects = ActivatedAbility::loyalty(
        GRIST_INSECT,
        ToolboxEffect::TokenThenMill {
            token: Box::new(insect()),
            subtype: INSECT.into(),
        }
        .into(),
    );
    let destroy = Effect::Destroy {
        target: chosen(
            FIRST_TARGET,
            vec![TargetKind::Creature, TargetKind::Planeswalker],
        ),
    };
    let sacrifice = ActivatedAbility::loyalty(
        GRIST_SACRIFICE,
        ToolboxEffect::MaySacrificeCreature {
            then: Box::new(destroy),
            description: GRIST_DESTROY.into(),
        }
        .into(),
    );
    let drain = ActivatedAbility::loyalty(
        GRIST_DRAIN,
        ToolboxEffect::LoseLifePerCreatureCardInGraveyard {
            player: PlayerSpec::Opponent,
        }
        .into(),
    );
    CardDefinition {
        name: "Grist, the Hunger Tide".into(),
        oracle_id: GRIST_ID.into(),
        mana_cost: Some(cost(&[M1, B, G])),
        colors: vec![Color::Black, Color::Green],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Grist"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(GRIST_LOYALTY),
        rules_text: GRIST_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![insects, sacrifice, drain]),
            static_abilities: OFF_BATTLEFIELD
                .iter()
                .map(|zone| (*zone, as_creature.clone()))
                .collect::<HashMap<_, _>>(),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// CR 607.2a: the second ability refers to the card the first one exiled.
fn skyclave_apparition() -> CardDefinition {
    let permanent = restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![
            not(card_type(CardType::Land)),
            not(filter(ExtendedFilter::Token)),
            Filter::ManaValueLessOrEqual(APPARITION_MANA_VALUE),
        ],
    );
    let exile = TriggeredAbility {
        target_optional: true,
        ..enters(
            ToolboxEffect::ExileLinked {
                target: chosen(FIRST_TARGET, vec![permanent]),
            }
            .into(),
            APPARITION_ENTERS,
        )
    };
    let illusion = triggered(
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        ToolboxEffect::TokenForExiled {
            token: Box::new(tokens::illusion()),
        }
        .into(),
        APPARITION_LEAVES,
    );
    CardDefinition {
        rules_text: APPARITION_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile, illusion]),
            ..Default::default()
        },
        ..vanilla(
            "Skyclave Apparition",
            APPARITION_ID,
            cost(&[M1, W, W]),
            &[Color::White],
            2,
            2,
            &["Kor", "Spirit"],
        )
    }
}
