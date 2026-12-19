use super::builders::basic_land;
use crate::game::ability::{FOREST, ISLAND, MOUNTAIN, PLAINS, SWAMP};
use crate::game::card::CardDefinition;

const BASIC_LANDS: [(&str, &str); 5] = [
    (PLAINS, "bc71ebf6-2056-41f7-be35-b2e5c34afa99"),
    (ISLAND, "b2c6aa39-2d2a-459c-a555-fb48ba993373"),
    (SWAMP, "56719f6a-1a6c-4c0a-8d21-18f7d7350b68"),
    (MOUNTAIN, "a3fb7228-e76b-4e96-a40e-20b5fed75685"),
    (FOREST, "b34bb2dc-c1af-4d77-b0b3-a0fb342a5fc6"),
];

pub(super) fn cards() -> Vec<CardDefinition> {
    BASIC_LANDS
        .iter()
        .map(|(name, oracle_id)| {
            let mut card = basic_land(name, oracle_id);
            card.rules_text = format!("({{T}}: Add {{{}}}.)", mana_letter(name));
            card
        })
        .collect()
}

fn mana_letter(land: &str) -> &'static str {
    match land {
        PLAINS => "W",
        ISLAND => "U",
        SWAMP => "B",
        MOUNTAIN => "R",
        FOREST => "G",
        _ => "",
    }
}
