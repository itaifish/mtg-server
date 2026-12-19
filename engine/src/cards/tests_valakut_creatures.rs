use super::tests_affinity_support::resolve_all;
use super::tests_amulet_lands::choose_named;
use super::tests_ponza_support::is_tapped;
use super::tests_support::{
    add_mana, cast, game, graveyard, in_graveyard, in_hand, in_library, object, permanent, resolve,
    ALICE,
};
use super::tests_valakut_support::{
    resolve_saying_yes, DRYAD, EXPLORER, FOREST, INVIGORATOR, MOUNTAIN,
};
use crate::engine::actions::{activate_ability, play_land};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::mana::ManaType;

const ELDER: &str = "Sakura-Tribe Elder";
const BOLT: &str = "Lightning Bolt";
const SACRIFICE: usize = 0;
const FIND_NOTHING: &str = "Find nothing";
const PLAINS: &str = "Plains";
const ISLAND: &str = "Island";
const SWAMP: &str = "Swamp";

// CR 305.2a: each of these permanents lets its controller play one more
// land each turn.
#[test]
fn icetill_explorer_and_dryad_each_allow_one_more_land_each_turn() {
    for name in [EXPLORER, DRYAD] {
        let mut state = game();
        permanent(&mut state, ALICE, name);
        let first = in_hand(&mut state, ALICE, FOREST);
        let second = in_hand(&mut state, ALICE, FOREST);
        let third = in_hand(&mut state, ALICE, FOREST);

        in_library(&mut state, ALICE, &[FOREST, FOREST]);

        play_land(&mut state, ALICE, first).unwrap();
        resolve_all(&mut state);
        play_land(&mut state, ALICE, second).unwrap();
        resolve_all(&mut state);

        assert!(play_land(&mut state, ALICE, third).is_err(), "{name}");
    }
}

#[test]
fn a_second_land_play_is_refused_without_an_extra_land_effect() {
    let mut state = game();
    let first = in_hand(&mut state, ALICE, FOREST);
    let second = in_hand(&mut state, ALICE, FOREST);

    play_land(&mut state, ALICE, first).unwrap();

    assert!(play_land(&mut state, ALICE, second).is_err());
}

// CR 305.1: Icetill Explorer lets Alice play a land from her graveyard, and
// the legal actions list it.
#[test]
fn icetill_explorer_plays_a_land_from_the_graveyard() {
    let mut state = game();
    permanent(&mut state, ALICE, EXPLORER);
    let land = in_graveyard(&mut state, ALICE, MOUNTAIN);
    in_library(&mut state, ALICE, &[FOREST]);

    let listed = for_player(&state, ALICE)
        .into_iter()
        .any(|action| matches!(action, LegalAction::PlayLand { object_id } if object_id == land));
    assert!(listed);

    play_land(&mut state, ALICE, land).unwrap();
    assert!(state.battlefield.contains(&land));
}

#[test]
fn a_land_in_the_graveyard_cannot_be_played_without_icetill_explorer() {
    let mut state = game();
    let land = in_graveyard(&mut state, ALICE, MOUNTAIN);

    assert!(play_land(&mut state, ALICE, land).is_err());
}

// CR 207.2c: landfall mills a card whenever a land enters under Alice's
// control.
#[test]
fn icetill_explorer_mills_a_card_when_a_land_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, EXPLORER);
    let top = in_library(&mut state, ALICE, &[FOREST])[0];
    let land = in_hand(&mut state, ALICE, MOUNTAIN);

    play_land(&mut state, ALICE, land).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&top));
}

// CR 305.6, 613.1d: the lands gain every basic land type and keep theirs.
#[test]
fn dryad_of_the_ilysian_grove_makes_each_land_every_basic_land_type() {
    let mut state = game();
    permanent(&mut state, ALICE, DRYAD);
    let forest = permanent(&mut state, ALICE, FOREST);

    let card = state.effective_card(forest).unwrap();
    for land_type in [PLAINS, ISLAND, SWAMP, MOUNTAIN, FOREST] {
        assert!(
            card.subtypes.contains(&land_type.to_string()),
            "{land_type}"
        );
    }
}

#[test]
fn sakura_tribe_elder_sacrifices_itself_for_a_basic_land_tapped() {
    let mut state = game();
    let elder = permanent(&mut state, ALICE, ELDER);
    let mountain = in_library(&mut state, ALICE, &[MOUNTAIN, "Stomping Ground"])[0];

    activate_ability(&mut state, ALICE, elder, SACRIFICE, vec![], &[]).unwrap();
    assert!(graveyard(&state, ALICE).contains(&elder));
    resolve(&mut state);
    choose_named(&mut state, ALICE, MOUNTAIN);

    assert!(state.battlefield.contains(&mountain));
    assert!(is_tapped(&state, mountain));
}

// CR 120.1: three damage lets Alice search for up to three lands.
#[test]
fn hexhaven_invigorator_searches_for_as_many_lands_as_the_damage_dealt() {
    let mut state = game();
    let invigorator = permanent(&mut state, ALICE, INVIGORATOR);
    let lands = in_library(&mut state, ALICE, &[FOREST, MOUNTAIN, FOREST, MOUNTAIN]);
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(invigorator)]).unwrap();
    resolve(&mut state);
    resolve_saying_yes(&mut state);
    choose_named(&mut state, ALICE, MOUNTAIN);
    choose_named(&mut state, ALICE, FOREST);
    choose_named(&mut state, ALICE, MOUNTAIN);

    let found = lands
        .iter()
        .filter(|land| state.battlefield.contains(land))
        .count();
    assert_eq!(found, 3);
    assert!(state.pending_decision.is_none());
    assert!(lands
        .iter()
        .filter(|land| state.battlefield.contains(land))
        .all(|land| is_tapped(&state, *land)));
}

#[test]
fn hexhaven_invigorator_may_find_fewer_lands() {
    let mut state = game();
    let invigorator = permanent(&mut state, ALICE, INVIGORATOR);
    in_library(&mut state, ALICE, &[FOREST, FOREST]);
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(invigorator)]).unwrap();
    resolve(&mut state);
    resolve_saying_yes(&mut state);
    let lands_before = state.battlefield.len();
    choose_named(&mut state, ALICE, FIND_NOTHING);

    assert_eq!(state.battlefield.len(), lands_before);
    assert!(state.battlefield.contains(&invigorator));
}
