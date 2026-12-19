use std::collections::BTreeMap;

use super::super::builders::{card_type, cost, on_battlefield, subtypes, triggered, G, M1, M2};
use super::texts::{
    DRYAD_OF_THE_ILYSIAN_GROVE_ID, DRYAD_OF_THE_ILYSIAN_GROVE_TEXT, HEXHAVEN_INVIGORATOR_ID,
    HEXHAVEN_INVIGORATOR_TEXT, ICETILL_EXPLORER_ID, ICETILL_EXPLORER_TEXT, SAKURA_TRIBE_ELDER_ID,
    SAKURA_TRIBE_ELDER_TEXT,
};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, FOREST, ISLAND, MOUNTAIN, PLAINS,
    SWAMP,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, RampRule, RuleAbility, StaticContinuous,
};
use crate::game::effect::valakut::ValakutEffect;
use crate::game::effect::{ControllerFilter, Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};
use crate::game::zone::ZoneType;

/// CR 305.6: the basic land types.
const BASIC_LAND_TYPES: [&str; 5] = [PLAINS, ISLAND, SWAMP, MOUNTAIN, FOREST];
const EXPLORER_POWER: i32 = 2;
const EXPLORER_TOUGHNESS: i32 = 4;
const DRYAD_POWER: i32 = 2;
const DRYAD_TOUGHNESS: i32 = 4;
const ELDER_SIZE: i32 = 1;
const INVIGORATOR_SIZE: i32 = 6;
const ONE: u32 = 1;
const KEYWORD_INSTANCE: u32 = 1;
const UNBOUND_DAMAGE: u32 = 0;
const LANDFALL_TRIGGER: &str = "Landfall \u{2014} Whenever a land you control enters, mill a card.";
const INVIGORATOR_TRIGGER: &str = "Whenever this creature is dealt damage, you may search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        icetill_explorer(),
        dryad_of_the_ilysian_grove(),
        sakura_tribe_elder(),
        hexhaven_invigorator(),
    ]
}

struct Body<'a> {
    name: &'a str,
    oracle_id: &'a str,
    rules_text: &'a str,
    mana_cost: &'a [ManaSymbol],
    power: i32,
    toughness: i32,
    creature_types: &'a [&'a str],
}

fn creature(body: Body, abilities: Abilities, keywords: &[Keyword]) -> CardDefinition {
    CardDefinition {
        name: body.name.into(),
        oracle_id: body.oracle_id.into(),
        mana_cost: Some(cost(body.mana_cost)),
        colors: vec![Color::Green],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(body.creature_types),
        power: Some(body.power),
        toughness: Some(body.toughness),
        rules_text: body.rules_text.into(),
        abilities,
        keywords: keywords
            .iter()
            .map(|keyword| (keyword.clone(), KEYWORD_INSTANCE))
            .collect::<BTreeMap<_, _>>(),
        ..Default::default()
    }
}

fn rule(rule: RampRule) -> StaticAbility {
    RuleAbility::Ramp(rule).into()
}

/// CR 207.2c: landfall is an ability word with no rules meaning.
fn icetill_explorer() -> CardDefinition {
    let landfall = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![card_type(CardType::Land)]),
        ],
        Effect::Mill {
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
        LANDFALL_TRIGGER,
    );
    creature(
        Body {
            name: "Icetill Explorer",
            oracle_id: ICETILL_EXPLORER_ID,
            rules_text: ICETILL_EXPLORER_TEXT,
            mana_cost: &[M2, G, G],
            power: EXPLORER_POWER,
            toughness: EXPLORER_TOUGHNESS,
            creature_types: &["Insect", "Scout"],
        },
        Abilities {
            triggered: on_battlefield(vec![landfall]),
            static_abilities: on_battlefield(vec![
                rule(RampRule::AdditionalLandEachTurn),
                rule(RampRule::PlayLandsFromGraveyard),
            ]),
            ..Default::default()
        },
        &[],
    )
}

/// CR 305.6, 613.1d: the land types are added in layer 4, and each basic
/// land type gives its mana ability.
fn dryad_of_the_ilysian_grove() -> CardDefinition {
    let every_basic_type: StaticAbility = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::You,
            card_types: vec![CardType::Land],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source: false,
        }),
        modification: Modification::AddTypes {
            card_types: vec![],
            subtypes: subtypes(&BASIC_LAND_TYPES),
            supertypes: vec![],
        },
        condition: None,
    }
    .into();
    CardDefinition {
        card_types: vec![CardType::Enchantment, CardType::Creature],
        ..creature(
            Body {
                name: "Dryad of the Ilysian Grove",
                oracle_id: DRYAD_OF_THE_ILYSIAN_GROVE_ID,
                rules_text: DRYAD_OF_THE_ILYSIAN_GROVE_TEXT,
                mana_cost: &[M2, G],
                power: DRYAD_POWER,
                toughness: DRYAD_TOUGHNESS,
                creature_types: &["Nymph", "Dryad"],
            },
            Abilities {
                static_abilities: on_battlefield(vec![
                    rule(RampRule::AdditionalLandEachTurn),
                    every_basic_type,
                ]),
                ..Default::default()
            },
            &[],
        )
    }
}

fn sakura_tribe_elder() -> CardDefinition {
    let search = ActivatedAbility::on_stack(
        vec![AbilityCost::SacrificeSelf],
        Effect::SearchLibrary {
            filter: LibraryFilter {
                card_types: vec![CardType::Land],
                basic: true,
                ..Default::default()
            },
            destination: ZoneType::Battlefield,
            count: ONE,
            reveal: false,
            tapped: true,
            shuffle: true,
        },
    );
    creature(
        Body {
            name: "Sakura-Tribe Elder",
            oracle_id: SAKURA_TRIBE_ELDER_ID,
            rules_text: SAKURA_TRIBE_ELDER_TEXT,
            mana_cost: &[M1, G],
            power: ELDER_SIZE,
            toughness: ELDER_SIZE,
            creature_types: &["Snake", "Shaman"],
        },
        Abilities {
            activated: on_battlefield(vec![search]),
            ..Default::default()
        },
        &[],
    )
}

fn hexhaven_invigorator() -> CardDefinition {
    let dealt_damage = triggered(
        TriggerEvent::DamageDealt,
        vec![TriggerFilter::DamageTargetIsSelf],
        ValakutEffect::SearchLandsForDamage {
            amount: UNBOUND_DAMAGE,
        }
        .into(),
        INVIGORATOR_TRIGGER,
    );
    creature(
        Body {
            name: "Hexhaven Invigorator",
            oracle_id: HEXHAVEN_INVIGORATOR_ID,
            rules_text: HEXHAVEN_INVIGORATOR_TEXT,
            mana_cost: &[G, G, G, G],
            power: INVIGORATOR_SIZE,
            toughness: INVIGORATOR_SIZE,
            creature_types: &["Chimera", "Horror"],
        },
        Abilities {
            triggered: on_battlefield(vec![dealt_damage]),
            ..Default::default()
        },
        &[Keyword::Vigilance],
    )
}
