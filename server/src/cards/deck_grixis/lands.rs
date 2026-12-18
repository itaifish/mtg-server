use super::super::builders::subtypes;
use super::texts::{
    SNOW_COVERED_ISLAND_ID, SNOW_COVERED_ISLAND_TEXT, SNOW_COVERED_SWAMP_ID,
    SNOW_COVERED_SWAMP_TEXT,
};
use crate::game::ability::{ISLAND, SWAMP};
use crate::game::card::{CardDefinition, CardType, Supertype};

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        snow_basic(
            "Snow-Covered Island",
            SNOW_COVERED_ISLAND_ID,
            ISLAND,
            SNOW_COVERED_ISLAND_TEXT,
        ),
        snow_basic(
            "Snow-Covered Swamp",
            SNOW_COVERED_SWAMP_ID,
            SWAMP,
            SNOW_COVERED_SWAMP_TEXT,
        ),
    ]
}

/// CR 205.4g, 305.6: a snow basic land has the mana ability of its basic
/// land type.
fn snow_basic(name: &str, oracle_id: &str, land_type: &str, text: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        subtypes: subtypes(&[land_type]),
        supertypes: vec![Supertype::Basic, Supertype::Snow],
        rules_text: text.into(),
        ..Default::default()
    }
}
