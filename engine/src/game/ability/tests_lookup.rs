use std::collections::{HashMap, HashSet};

use super::basic_land::BASIC_LAND_MANA;
use super::{
    intrinsic_land_ability, Abilities, AbilityCost, AbilityEffect, ActivatedAbility, FOREST,
    ISLAND, MOUNTAIN, PLAINS, SWAMP,
};
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::zone::ZoneType;

const BASIC_LAND_TYPES: [&str; 5] = [PLAINS, ISLAND, SWAMP, MOUNTAIN, FOREST];

#[test]
fn every_basic_land_type_has_one_table_row() {
    let in_table: Vec<&str> = BASIC_LAND_MANA.iter().map(|(name, _)| *name).collect();
    assert_eq!(in_table, BASIC_LAND_TYPES);
}

#[test]
fn basic_land_types_add_five_different_mana_types() {
    let mana_types: HashSet<ManaType> = BASIC_LAND_MANA.iter().map(|(_, mana)| *mana).collect();
    assert_eq!(mana_types.len(), BASIC_LAND_MANA.len());
    assert!(!mana_types.contains(&ManaType::Colorless));
}

#[test]
fn every_table_row_resolves_to_its_mana_ability() {
    for (land_type, mana_type) in BASIC_LAND_MANA {
        let ability = intrinsic_land_ability(land_type)
            .unwrap_or_else(|| panic!("no intrinsic ability for {land_type}"));
        assert!(ability.is_mana_ability);
        assert_eq!(ability.costs, vec![AbilityCost::TapSelf]);
        match ability.effect {
            AbilityEffect::AddMana(produced) => {
                assert_eq!(produced, vec![ManaProduction::new(mana_type, 1)]);
            }
            AbilityEffect::AddManaConditional { .. }
            | AbilityEffect::AddManaWithEffect { .. }
            | AbilityEffect::Effect(_) => {
                panic!("{land_type} does not add mana")
            }
        }
    }
}

#[test]
fn lookup_is_case_sensitive() {
    assert!(intrinsic_land_ability("forest").is_none());
    assert!(intrinsic_land_ability("").is_none());
}

#[test]
fn getters_return_the_abilities_of_the_requested_zone() {
    let abilities = Abilities {
        activated: HashMap::from([(
            ZoneType::Battlefield,
            vec![ActivatedAbility::tap_for(ManaType::Red)],
        )]),
        ..Default::default()
    };

    assert_eq!(abilities.activated_in(ZoneType::Battlefield).len(), 1);
    assert!(abilities.activated_in(ZoneType::Graveyard).is_empty());
}

#[test]
fn getters_return_an_empty_slice_when_nothing_is_registered() {
    let abilities = Abilities::default();

    assert!(abilities.activated_in(ZoneType::Battlefield).is_empty());
    assert!(abilities.triggered_in(ZoneType::Battlefield).is_empty());
    assert!(abilities.static_in(ZoneType::Battlefield).is_empty());
}
