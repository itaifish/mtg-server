use std::collections::HashMap;

use super::{
    all_activated, Abilities, AbilityCost, ActivatedAbility, BASIC_LAND_TYPES, FOREST, MOUNTAIN,
};
use crate::cards::card_by_name;
use crate::game::card::{CardDefinition, CardType};
use crate::game::mana::ManaType;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const RED_LAND: &str = "Arena of Glory";
const EVERY_LAND_TYPE: &str = "Leyline of the Guildpact";
const LIFE: u32 = 1;
const ONCE: usize = 1;

fn land(types: &[&str], printed: Vec<ActivatedAbility>) -> CardDefinition {
    CardDefinition {
        name: "Test Land".into(),
        card_types: vec![CardType::Land],
        subtypes: types.iter().map(|land_type| (*land_type).into()).collect(),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Battlefield, printed)]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn times_listed(abilities: &[ActivatedAbility], mana_type: ManaType) -> usize {
    let tap_for = ActivatedAbility::tap_for(mana_type);
    abilities
        .iter()
        .filter(|ability| **ability == tap_for)
        .count()
}

// CR 305.6: the Mountain type gives the land "{T}: Add {R}", which it has.
#[test]
fn a_land_that_has_the_ability_of_its_land_type_lists_it_once() {
    let printed = vec![ActivatedAbility::tap_for(ManaType::Red)];
    let definition = land(&[MOUNTAIN, FOREST], printed.clone());

    let abilities = all_activated(&definition, ZoneType::Battlefield);

    assert_eq!(times_listed(&abilities, ManaType::Red), ONCE);
    assert_eq!(times_listed(&abilities, ManaType::Green), ONCE);
    assert_eq!(abilities.len(), printed.len() + ONCE);
}

#[test]
fn a_printed_ability_with_another_cost_stays_beside_the_intrinsic_one() {
    let painful = ActivatedAbility {
        costs: vec![AbilityCost::TapSelf, AbilityCost::PayLife(LIFE)],
        ..ActivatedAbility::tap_for(ManaType::Red)
    };
    let definition = land(&[MOUNTAIN], vec![painful.clone()]);

    let abilities = all_activated(&definition, ZoneType::Battlefield);

    assert_eq!(
        abilities,
        [painful, ActivatedAbility::tap_for(ManaType::Red)]
    );
}

// CR 305.6, 305.7: the land gains every basic land type and keeps its
// printed abilities, one of which is the ability of the Mountain type.
#[test]
fn a_red_land_that_gains_every_basic_land_type_adds_red_with_one_ability() {
    let mut state = two_player_game();
    let printed = card_by_name(RED_LAND).unwrap().clone();
    let printed_abilities = printed
        .abilities
        .activated_in(ZoneType::Battlefield)
        .to_vec();
    let arena = add_object(&mut state, ALICE, printed);
    let leyline = add_object(
        &mut state,
        ALICE,
        card_by_name(EVERY_LAND_TYPE).unwrap().clone(),
    );
    state.battlefield.extend([arena, leyline]);

    let abilities = state
        .effective_card(arena)
        .unwrap()
        .activated_abilities(ZoneType::Battlefield);

    assert_eq!(abilities[..printed_abilities.len()], printed_abilities);
    assert_eq!(times_listed(&abilities, ManaType::Red), ONCE);
    assert_eq!(
        abilities.len(),
        printed_abilities.len() + BASIC_LAND_TYPES.len() - ONCE
    );
}
