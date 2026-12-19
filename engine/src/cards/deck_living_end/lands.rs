use super::super::builders::{on_battlefield, subtypes};
use super::super::deck_affinity::pay_life_or_tapped;
use super::super::lands::surveil_land;
use super::texts::*;
use crate::game::ability::{Abilities, FOREST, ISLAND, MOUNTAIN, PLAINS};
use crate::game::card::{CardDefinition, CardType};

const SHOCK_LIFE: u32 = 2;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        shock_land(
            "Temple Garden",
            TEMPLE_GARDEN_ID,
            [FOREST, PLAINS],
            TEMPLE_GARDEN_TEXT,
        ),
        shock_land(
            "Stomping Ground",
            STOMPING_GROUND_ID,
            [MOUNTAIN, FOREST],
            STOMPING_GROUND_TEXT,
        ),
        shock_land(
            "Breeding Pool",
            BREEDING_POOL_ID,
            [FOREST, ISLAND],
            BREEDING_POOL_TEXT,
        ),
        surveil_land(
            "Hedge Maze",
            HEDGE_MAZE_ID,
            [FOREST, ISLAND],
            HEDGE_MAZE_TEXT,
        ),
        surveil_land(
            "Commercial District",
            COMMERCIAL_DISTRICT_ID,
            [MOUNTAIN, FOREST],
            COMMERCIAL_DISTRICT_TEXT,
        ),
    ]
}

/// CR 614.12a: a land with two basic land types that enters tapped unless
/// its controller pays 2 life. The subtypes supply the mana abilities
/// (CR 305.6).
pub(in crate::cards) fn shock_land(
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
