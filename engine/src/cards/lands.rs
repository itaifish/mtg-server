use super::builders::{on_battlefield, subtypes};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility, FOREST, ISLAND,
    MOUNTAIN, PLAINS, SWAMP,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{ManaProduction, ManaRestriction, ManaType};
use crate::game::zone::ZoneType;

const ARID_MESA_ORACLE_ID: &str = "c5acf2a5-40f4-433d-a74d-1cb56c521464";
const MARSH_FLATS_ORACLE_ID: &str = "dab520d0-20b4-4273-ba6b-eb07f85ea433";
const FLOODED_STRAND_ORACLE_ID: &str = "f3c7af78-a77d-4134-82a2-a5ce84285a84";
const MISTY_RAINFOREST_ORACLE_ID: &str = "09dd85aa-47bc-4713-a9b9-8b52ff2285ed";
const WINDSWEPT_HEATH_ORACLE_ID: &str = "29737a60-3ebd-40d9-b935-c4f54b90d45d";
const BLOODSTAINED_MIRE_ORACLE_ID: &str = "fc0707c7-d504-4ccf-a0d2-3eb6e26e7a57";
const POLLUTED_DELTA_ORACLE_ID: &str = "ef86989d-ce80-4e55-aece-7d11710eeffa";
const WOODED_FOOTHILLS_ORACLE_ID: &str = "6587a463-a108-4854-b6d1-944e89b8c8a4";
const SCALDING_TARN_ORACLE_ID: &str = "cb027150-848c-4a66-88ad-e20222304dd8";
const VERDANT_CATACOMBS_ORACLE_ID: &str = "67d60b24-d429-4ded-90d9-06e49f28c396";
const WASTES_ORACLE_ID: &str = "05d24b0c-904a-46b6-b42a-96a4d91a0dd4";
const ELEGANT_PARLOR_ORACLE_ID: &str = "9ea747cf-5d04-4aa7-bdc3-8145860cd1ba";
const ELDRAZI_TEMPLE_ORACLE_ID: &str = "7fab8d65-af51-47d3-8f10-2676bf6e8ba3";
const URZAS_MINE_ORACLE_ID: &str = "33e85a8a-86df-4cdc-a9cc-8cbabe92c3c0";
const URZAS_POWER_PLANT_ORACLE_ID: &str = "e11966cd-2ee3-4df4-b099-abf42dcdf0db";
const URZAS_TOWER_ORACLE_ID: &str = "32fbb638-ab14-4e8b-a07a-d4c44e3496f2";
const UGINS_LABYRINTH_ORACLE_ID: &str = "d565cd3d-68d4-4039-9e45-7e69e31d0ffb";

const URZAS_MINE: &str = "Urza's Mine";
const URZAS_POWER_PLANT_NAME: &str = "Urza's Power Plant";
const URZAS_TOWER: &str = "Urza's Tower";
const URZAS_SUBTYPE: &str = "Urza's";
const MINE_SUBTYPE: &str = "Mine";
const POWER_PLANT_SUBTYPE: &str = "Power-Plant";
const TOWER_SUBTYPE: &str = "Tower";

const ELEGANT_PARLOR_TEXT: &str = "({T}: Add {R} or {W}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)";

const VOWELS: &str = "aeiou";
const FETCH_LIFE_COST: u32 = 1;
const SURVEIL_COUNT: u32 = 1;
const URZA_BONUS_MANA: u32 = 1;
const TOWER_BONUS_MANA: u32 = 2;
const TEMPLE_MANA: u32 = 2;
const IMPRINT_MIN_MANA_VALUE: u32 = 7;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![
        wastes(),
        eldrazi_temple(),
        elegant_parlor(),
        ugins_labyrinth(),
    ];
    cards.extend(fetch_lands());
    cards.extend(urza_lands());
    cards
}

fn fetch_lands() -> Vec<CardDefinition> {
    [
        ("Arid Mesa", ARID_MESA_ORACLE_ID, [MOUNTAIN, PLAINS]),
        ("Marsh Flats", MARSH_FLATS_ORACLE_ID, [PLAINS, SWAMP]),
        ("Flooded Strand", FLOODED_STRAND_ORACLE_ID, [PLAINS, ISLAND]),
        (
            "Misty Rainforest",
            MISTY_RAINFOREST_ORACLE_ID,
            [FOREST, ISLAND],
        ),
        (
            "Windswept Heath",
            WINDSWEPT_HEATH_ORACLE_ID,
            [FOREST, PLAINS],
        ),
        (
            "Bloodstained Mire",
            BLOODSTAINED_MIRE_ORACLE_ID,
            [SWAMP, MOUNTAIN],
        ),
        ("Polluted Delta", POLLUTED_DELTA_ORACLE_ID, [ISLAND, SWAMP]),
        ("Scalding Tarn", SCALDING_TARN_ORACLE_ID, [ISLAND, MOUNTAIN]),
        (
            "Wooded Foothills",
            WOODED_FOOTHILLS_ORACLE_ID,
            [MOUNTAIN, FOREST],
        ),
        (
            "Verdant Catacombs",
            VERDANT_CATACOMBS_ORACLE_ID,
            [SWAMP, FOREST],
        ),
    ]
    .into_iter()
    .map(|(name, oracle_id, land_types)| fetch_land(name, oracle_id, land_types))
    .collect()
}

/// CR 701.23, 701.24: the fetch land template. The search is an activated
/// ability, not a mana ability, so it goes on the stack.
fn fetch_land(name: &str, oracle_id: &str, land_types: [&str; 2]) -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::TapSelf,
            AbilityCost::PayLife(FETCH_LIFE_COST),
            AbilityCost::SacrificeSelf,
        ],
        Effect::SearchLibrary {
            filter: LibraryFilter {
                card_types: vec![CardType::Land],
                any_subtypes: land_types.iter().map(|land| (*land).to_string()).collect(),
                ..Default::default()
            },
            destination: ZoneType::Battlefield,
            count: 1,
            reveal: false,
            tapped: false,
            shuffle: true,
        },
    );
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        rules_text: format!(
            "{{T}}, Pay 1 life, Sacrifice this land: Search your library for {} {} or {} card, put it onto the battlefield, then shuffle.",
            article(land_types[0]),
            land_types[0],
            land_types[1]
        ),
        ..Default::default()
    }
}

/// "an Island", "a Swamp".
fn article(noun: &str) -> &'static str {
    let starts_with_vowel = noun
        .chars()
        .next()
        .is_some_and(|first| VOWELS.contains(first.to_ascii_lowercase()));
    if starts_with_vowel {
        "an"
    } else {
        "a"
    }
}

fn urza_lands() -> Vec<CardDefinition> {
    vec![
        urza_land(
            URZAS_MINE,
            URZAS_MINE_ORACLE_ID,
            MINE_SUBTYPE,
            [POWER_PLANT_SUBTYPE, TOWER_SUBTYPE],
            URZA_BONUS_MANA,
        ),
        urza_land(
            URZAS_POWER_PLANT_NAME,
            URZAS_POWER_PLANT_ORACLE_ID,
            POWER_PLANT_SUBTYPE,
            [MINE_SUBTYPE, TOWER_SUBTYPE],
            URZA_BONUS_MANA,
        ),
        urza_land(
            URZAS_TOWER,
            URZAS_TOWER_ORACLE_ID,
            TOWER_SUBTYPE,
            [MINE_SUBTYPE, POWER_PLANT_SUBTYPE],
            TOWER_BONUS_MANA,
        ),
    ]
}

/// CR 106.6: each Urza land adds one colorless mana, or more when the
/// other two land types are on the battlefield.
fn urza_land(
    name: &str,
    oracle_id: &str,
    subtype: &str,
    needed: [&str; 2],
    bonus: u32,
) -> CardDefinition {
    let condition = Condition::ControlsAll(vec![
        Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![Filter::HasSubtype(needed[0].into())],
        },
        Selector::Permanents {
            controller: ControllerFilter::You,
            filters: vec![Filter::HasSubtype(needed[1].into())],
        },
    ]);
    let ability = ActivatedAbility::mana_conditional(
        vec![AbilityCost::TapSelf],
        vec![ManaProduction::new(ManaType::Colorless, 1)],
        vec![ManaProduction::new(ManaType::Colorless, bonus)],
        condition,
    );
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[URZAS_SUBTYPE, subtype]),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn wastes() -> CardDefinition {
    CardDefinition {
        name: "Wastes".into(),
        oracle_id: WASTES_ORACLE_ID.into(),
        card_types: vec![CardType::Land],
        supertypes: vec![Supertype::Basic],
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Colorless)]),
            ..Default::default()
        },
        rules_text: "{T}: Add {C}.".into(),
        ..Default::default()
    }
}

fn eldrazi_temple() -> CardDefinition {
    let second = ActivatedAbility::mana(
        vec![AbilityCost::TapSelf],
        vec![ManaProduction {
            mana_type: ManaType::Colorless,
            amount: TEMPLE_MANA,
            restriction: Some(ManaRestriction::EldraziSpellOrAbility),
        }],
    );
    CardDefinition {
        name: "Eldrazi Temple".into(),
        oracle_id: ELDRAZI_TEMPLE_ORACLE_ID.into(),
        card_types: vec![CardType::Land],
        abilities: Abilities {
            activated: on_battlefield(vec![
                ActivatedAbility::tap_for(ManaType::Colorless),
                second,
            ]),
            ..Default::default()
        },
        rules_text: "{T}: Add {C}.\n{T}: Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells or activate abilities of colorless Eldrazi.".into(),
        ..Default::default()
    }
}

fn elegant_parlor() -> CardDefinition {
    surveil_land(
        "Elegant Parlor",
        ELEGANT_PARLOR_ORACLE_ID,
        [MOUNTAIN, PLAINS],
        ELEGANT_PARLOR_TEXT,
    )
}

/// A land with two basic land types that enters tapped and surveils 1. The
/// subtypes supply the mana abilities (CR 305.6).
pub(super) fn surveil_land(
    name: &str,
    oracle_id: &str,
    land_types: [&str; 2],
    rules_text: &str,
) -> CardDefinition {
    let static_abilities = on_battlefield(vec![StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::EntersTapped,
        is_self_replacement: true,
    }]);
    let triggered = on_battlefield(vec![TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: Effect::Surveil {
            count: Value::Constant(SURVEIL_COUNT),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "When this land enters, surveil 1.".into(),
    }]);
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&land_types),
        rules_text: rules_text.into(),
        abilities: Abilities {
            triggered,
            static_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// CR 702.61: imprint. The exiled card is linked to this land by a named
/// counter, and the mana ability checks it.
fn ugins_labyrinth() -> CardDefinition {
    let imprint = TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: Effect::Imprint {
            filter: LibraryFilter {
                colorless: true,
                mana_value_at_least: Some(IMPRINT_MIN_MANA_VALUE),
                ..Default::default()
            },
        },
        needs_targets: false,
        target_optional: false,
        description: "You may exile a colorless card with mana value 7 or greater from your hand."
            .into(),
    };
    let return_card =
        ActivatedAbility::on_stack(vec![AbilityCost::TapSelf], Effect::ReturnImprinted);
    let mana = ActivatedAbility::mana_conditional(
        vec![AbilityCost::TapSelf],
        vec![ManaProduction::new(ManaType::Colorless, 1)],
        vec![ManaProduction::new(ManaType::Colorless, 1)],
        Condition::SourceHasImprint,
    );
    CardDefinition {
        name: "Ugin's Labyrinth".into(),
        oracle_id: UGINS_LABYRINTH_ORACLE_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: "Imprint \u{2014} When this land enters, you may exile a colorless card with mana value 7 or greater from your hand.\n{T}: Add {C}. If a card is exiled with this land, add {C}{C} instead.\n{T}: Return the exiled card to its owner's hand.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![mana, return_card]),
            triggered: on_battlefield(vec![imprint]),
            ..Default::default()
        },
        ..Default::default()
    }
}
