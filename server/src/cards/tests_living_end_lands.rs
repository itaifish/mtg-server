use super::card_by_name;
use super::tests_support::{game, in_hand, in_library, ALICE};
use crate::engine::actions::play_land;
use crate::game::ability::{FOREST, ISLAND, MOUNTAIN, PLAINS};

const SHOCK_LANDS: [(&str, [&str; 2]); 3] = [
    ("Temple Garden", [FOREST, PLAINS]),
    ("Stomping Ground", [MOUNTAIN, FOREST]),
    ("Breeding Pool", [FOREST, ISLAND]),
];
const SURVEIL_LANDS: [(&str, [&str; 2]); 2] = [
    ("Hedge Maze", [FOREST, ISLAND]),
    ("Commercial District", [MOUNTAIN, FOREST]),
];

// CR 305.6: the basic land types supply the mana abilities.
#[test]
fn the_new_dual_lands_carry_both_basic_land_types() {
    for (name, types) in SHOCK_LANDS.iter().chain(&SURVEIL_LANDS) {
        let card = card_by_name(name).unwrap();
        for land_type in types {
            assert!(
                card.subtypes.iter().any(|subtype| subtype == land_type),
                "{name}"
            );
        }
    }
}

#[test]
fn a_surveil_land_enters_tapped() {
    for (name, _) in SURVEIL_LANDS {
        let mut state = game();
        in_library(&mut state, ALICE, &["Island"]);
        let land = in_hand(&mut state, ALICE, name);
        play_land(&mut state, ALICE, land).unwrap();
        assert!(state.objects[&land].tapped, "{name}");
    }
}

// CR 614.12a: the shock land asks to pay 2 life as it enters.
#[test]
fn a_shock_land_asks_for_two_life_as_it_enters() {
    for (name, _) in SHOCK_LANDS {
        let mut state = game();
        let land = in_hand(&mut state, ALICE, name);
        play_land(&mut state, ALICE, land).unwrap();
        assert!(state.pending_decision.is_some(), "{name}");
    }
}
