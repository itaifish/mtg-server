use super::ActivatedAbility;
use crate::game::mana::ManaType;

pub const PLAINS: &str = "Plains";
pub const ISLAND: &str = "Island";
pub const SWAMP: &str = "Swamp";
pub const MOUNTAIN: &str = "Mountain";
pub const FOREST: &str = "Forest";

/// CR 305.6: the basic land types.
pub const BASIC_LAND_TYPES: [&str; 5] = [PLAINS, ISLAND, SWAMP, MOUNTAIN, FOREST];

/// CR 305.6: each basic land type and the mana its intrinsic ability adds.
pub(super) const BASIC_LAND_MANA: [(&str, ManaType); 5] = [
    (PLAINS, ManaType::White),
    (ISLAND, ManaType::Blue),
    (SWAMP, ManaType::Black),
    (MOUNTAIN, ManaType::Red),
    (FOREST, ManaType::Green),
];

/// CR 305.6
pub fn intrinsic_land_ability(subtype: &str) -> Option<ActivatedAbility> {
    BASIC_LAND_MANA
        .iter()
        .find(|(land_type, _)| *land_type == subtype)
        .map(|&(_, mana_type)| ActivatedAbility::tap_for(mana_type))
}
