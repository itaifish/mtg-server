use super::tests_ponza_support::{alice_has_priority, bobs_turn};
use super::tests_support::{
    add_mana, game, graveyard, in_graveyard, object, permanent, resolve, ALICE, BOB,
};
use super::tests_valakut_support::{EXPLORER, MOUNTAIN};
use crate::engine::actions::{activate_ability, cast_spell_with, play_land};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

const OUPHE: &str = "Collector Ouphe";
const GORILLA: &str = "Guerrilla Gorilla";
const JAILER: &str = "Soulless Jailer";
const MAP: &str = "Expedition Map";
const SPHERE: &str = "Damping Sphere";
const MENDING: &str = "Faithful Mending";
const GRISELBRAND: &str = "Griselbrand";
const FIRST_ABILITY: usize = 0;
const MAP_MANA: u32 = 2;
const FLASHBACK: CastWay = CastWay::Alternative(0);
const MENDING_FLASHBACK_MANA: u32 = 3;

// CR 602.5: no player can activate an artifact's abilities.
#[test]
fn collector_ouphe_stops_the_activated_abilities_of_artifacts() {
    let mut state = game();
    permanent(&mut state, BOB, OUPHE);
    let map = permanent(&mut state, ALICE, MAP);
    add_mana(&mut state, ALICE, ManaType::Colorless, MAP_MANA);

    assert!(activate_ability(&mut state, ALICE, map, FIRST_ABILITY, vec![], &[]).is_err());
}

#[test]
fn guerrilla_gorilla_destroys_a_noncreature_artifact() {
    let mut state = game();
    let gorilla = permanent(&mut state, ALICE, GORILLA);
    let sphere = permanent(&mut state, BOB, SPHERE);

    activate_ability(
        &mut state,
        ALICE,
        gorilla,
        FIRST_ABILITY,
        vec![object(sphere)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&sphere));
    assert!(graveyard(&state, ALICE).contains(&gorilla));
}

#[test]
fn guerrilla_gorilla_cannot_target_an_artifact_creature() {
    let mut state = game();
    let gorilla = permanent(&mut state, ALICE, GORILLA);
    let jailer = permanent(&mut state, BOB, JAILER);

    let refused = activate_ability(
        &mut state,
        ALICE,
        gorilla,
        FIRST_ABILITY,
        vec![object(jailer)],
        &[],
    );

    assert!(refused.is_err());
}

// CR 602.5d: "Activate only as a sorcery."
#[test]
fn guerrilla_gorilla_activates_only_as_a_sorcery() {
    let mut state = game();
    let gorilla = permanent(&mut state, ALICE, GORILLA);
    let sphere = permanent(&mut state, BOB, SPHERE);
    bobs_turn(&mut state);
    alice_has_priority(&mut state);

    let refused = activate_ability(
        &mut state,
        ALICE,
        gorilla,
        FIRST_ABILITY,
        vec![object(sphere)],
        &[],
    );

    assert!(refused.is_err());
}

#[test]
fn soulless_jailer_keeps_permanent_cards_in_graveyards_from_entering() {
    let mut state = game();
    permanent(&mut state, BOB, JAILER);
    let griselbrand = in_graveyard(&mut state, ALICE, GRISELBRAND);
    let mountain = in_graveyard(&mut state, ALICE, MOUNTAIN);

    assert!(state.entry_from_zone_prohibited(griselbrand, ZoneType::Graveyard));
    assert!(state.entry_from_zone_prohibited(mountain, ZoneType::Graveyard));
}

#[test]
fn soulless_jailer_stops_icetill_explorer_playing_a_land_from_the_graveyard() {
    let mut state = game();
    permanent(&mut state, ALICE, EXPLORER);
    permanent(&mut state, BOB, JAILER);
    let mountain = in_graveyard(&mut state, ALICE, MOUNTAIN);

    assert!(play_land(&mut state, ALICE, mountain).is_err());
}

// CR 101.2: flashback casts a noncreature spell from the graveyard, which
// the Jailer forbids.
#[test]
fn soulless_jailer_stops_noncreature_spells_cast_from_a_graveyard() {
    let mut state = game();
    permanent(&mut state, BOB, JAILER);
    let mending = in_graveyard(&mut state, ALICE, MENDING);
    add_mana(&mut state, ALICE, ManaType::Blue, MENDING_FLASHBACK_MANA);
    add_mana(&mut state, ALICE, ManaType::White, MENDING_FLASHBACK_MANA);

    let refused = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: mending,
            targets: Some(vec![]),
            way: Some(FLASHBACK),
            ..Default::default()
        },
    );

    assert!(refused.is_err());
}
