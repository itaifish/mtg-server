use super::super::builders::{on_battlefield, subtypes};
use super::super::deck_affinity::pay_life_or_tapped;
use super::super::lands::surveil_land;
use crate::game::ability::{Abilities, ISLAND, MOUNTAIN, SWAMP};
use crate::game::card::{CardDefinition, CardType};

const SHOCK_LIFE: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        shock_land(
            "Blood Crypt",
            "43985bbc-a0f6-4812-984e-392bc8562633",
            [SWAMP, MOUNTAIN],
            "({T}: Add {B} or {R}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
        ),
        shock_land(
            "Watery Grave",
            "fc9ec820-4245-4a96-b009-5308a818ca58",
            [ISLAND, SWAMP],
            "({T}: Add {U} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped.",
        ),
        surveil_land(
            "Raucous Theater",
            "04e5e84f-8fd4-43ab-8f9d-5b24646f7ae5",
            [SWAMP, MOUNTAIN],
            "({T}: Add {B} or {R}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
        surveil_land(
            "Undercity Sewers",
            "08d80efc-9542-4ba2-824c-c8615d8d07f2",
            [ISLAND, SWAMP],
            "({T}: Add {U} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)",
        ),
    ]
}

/// CR 614.12a: a land with two basic land types that enters tapped unless
/// its controller pays 2 life. The subtypes supply the mana abilities
/// (CR 305.6).
fn shock_land(
    name: &str,
    oracle_id: &str,
    land_types: [&str; 2],
    rules_text: &str,
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&land_types),
        rules_text: rules_text.into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![pay_life_or_tapped(SHOCK_LIFE)]),
            ..Default::default()
        },
        ..Default::default()
    }
}
