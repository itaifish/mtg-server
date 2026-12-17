use super::card_by_name;
use super::tests_affinity_support::paid;
use super::tests_rakdos_support::settle;
use super::tests_support::{add_mana, game, graveyard, hand, in_hand, in_library, ALICE};
use crate::engine::actions::{activate_ability, play_land};
use crate::game::ability::{FOREST, PLAINS, SWAMP};
use crate::game::mana::ManaType;

const TRIOME: &str = "Indatha Triome";
const PORTICO: &str = "Lush Portico";
const CYCLING: usize = 0;
const CYCLING_COST: u32 = 3;

// CR 305.6: the basic land types supply the mana abilities.
#[test]
fn the_domain_lands_carry_their_basic_land_types() {
    for (name, types) in [
        (TRIOME, &[PLAINS, SWAMP, FOREST][..]),
        (PORTICO, &[FOREST, PLAINS][..]),
    ] {
        let card = card_by_name(name).unwrap();
        assert_eq!(card.subtypes.len(), types.len(), "{name}");
        for land_type in types {
            assert!(card.subtypes.iter().any(|subtype| subtype == land_type));
        }
    }
}

#[test]
fn indatha_triome_enters_tapped() {
    let mut state = game();
    let triome = in_hand(&mut state, ALICE, TRIOME);
    play_land(&mut state, ALICE, triome).unwrap();
    assert!(state.battlefield.contains(&triome));
    assert!(state.objects[&triome].tapped);
}

// CR 702.29a
#[test]
fn indatha_triome_cycles_for_three_mana() {
    let mut state = game();
    let triome = in_hand(&mut state, ALICE, TRIOME);
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    let payment = [paid(ManaType::Red, CYCLING_COST)];

    assert!(activate_ability(&mut state, ALICE, triome, CYCLING, vec![], &payment).is_err());
    add_mana(&mut state, ALICE, ManaType::Red, CYCLING_COST);
    activate_ability(&mut state, ALICE, triome, CYCLING, vec![], &payment).unwrap();
    assert_eq!(graveyard(&state, ALICE), vec![triome]);
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
}

#[test]
fn lush_portico_enters_tapped_and_surveils_one() {
    let mut state = game();
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    let portico = in_hand(&mut state, ALICE, PORTICO);
    play_land(&mut state, ALICE, portico).unwrap();
    assert!(state.objects[&portico].tapped);
    settle(&mut state);

    // `settle` answers yes, which puts the card in the graveyard.
    assert_eq!(graveyard(&state, ALICE), vec![top]);
}
