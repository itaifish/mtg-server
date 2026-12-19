use super::super::deck_living_end::lands::shock_land;
use super::texts::{OVERGROWN_TOMB_ID, OVERGROWN_TOMB_TEXT};
use crate::game::ability::{FOREST, SWAMP};
use crate::game::card::CardDefinition;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![shock_land(
        "Overgrown Tomb",
        OVERGROWN_TOMB_ID,
        [SWAMP, FOREST],
        OVERGROWN_TOMB_TEXT,
    )]
}
