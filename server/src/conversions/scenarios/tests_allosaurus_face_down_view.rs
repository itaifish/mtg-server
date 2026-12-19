use std::collections::BTreeSet;

use mtg_engine::cards::tests_allosaurus_support::{choose_objects, start_next_upkeep, FOREST};
use mtg_engine::cards::tests_decklists::ALLOSAURUS_MAIN;
use mtg_engine::cards::tests_ponza_support::bobs_turn;
use mtg_engine::cards::tests_support::{definition, game, permanent, resolve, ALICE, BOB};
use mtg_engine::deck::loader::{load_deck, DeckEntry};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::effect::allosaurus::FACE_DOWN_NAME;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use crate::conversions::game_state_output;

const OCULUS: &str = "Abhorrent Oculus";
const RIDER: &str = "Allosaurus Rider";

/// A game with Alice's frozen main deck loaded, so every card has the id
/// its decklist entry gave it.
struct Manifested {
    state: GameState,
    face_down: ObjectId,
    decklist_ids: BTreeSet<ObjectId>,
    first_id_after_load: ObjectId,
}

fn decklist() -> Vec<DeckEntry> {
    ALLOSAURUS_MAIN
        .iter()
        .map(|(name, count)| DeckEntry {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}

fn first_in_library(state: &GameState, name: &str) -> ObjectId {
    state.player_zones[ALICE]
        .library
        .iter()
        .copied()
        .find(|object_id| state.objects[object_id].definition.name == name)
        .unwrap_or_else(|| panic!("no {name} in the library"))
}

fn put_on_top(state: &mut GameState, object_id: ObjectId) {
    let library = &mut state.player_zones.get_mut(ALICE).unwrap().library;
    library.retain(|id| *id != object_id);
    library.push(object_id);
}

/// Alice's Oculus manifests dread in Bob's upkeep with `other` and `chosen`
/// on top of her library, and she manifests `chosen`.
fn manifest(chosen: &str, other: &str) -> Manifested {
    let mut state = game();
    load_deck(&mut state, ALICE, &decklist()).unwrap();
    let decklist_ids: BTreeSet<ObjectId> = state.objects.keys().copied().collect();
    let first_id_after_load = state.next_object_id;
    let other_card = first_in_library(&state, other);
    let chosen_card = first_in_library(&state, chosen);
    put_on_top(&mut state, other_card);
    put_on_top(&mut state, chosen_card);
    permanent(&mut state, ALICE, OCULUS);
    bobs_turn(&mut state);
    start_next_upkeep(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[chosen_card]);
    let face_down = state
        .battlefield
        .iter()
        .copied()
        .find(|object_id| state.objects[object_id].definition.name == FACE_DOWN_NAME)
        .expect("a face-down permanent");
    Manifested {
        state,
        face_down,
        decklist_ids,
        first_id_after_load,
    }
}

fn battlefield(state: &GameState, viewer: Option<&str>) -> Vec<api::PermanentInfo> {
    game_state_output(state, viewer).battlefield.unwrap()
}

fn face_down_info(game: &Manifested, viewer: Option<&str>) -> api::PermanentInfo {
    battlefield(&game.state, viewer)
        .into_iter()
        .find(|permanent| permanent.object_id == game.face_down as i64)
        .expect("the face-down permanent in the view")
}

#[test]
fn a_manifested_card_gets_an_id_no_decklist_entry_gave() {
    let game = manifest(RIDER, FOREST);

    assert!(!game.decklist_ids.contains(&game.face_down));
    assert!(game.face_down > game.first_id_after_load);
}

#[test]
fn the_opponent_and_a_spectator_see_the_same_battlefield_whichever_card_was_manifested() {
    let rider = manifest(RIDER, FOREST);
    let forest = manifest(FOREST, RIDER);

    for viewer in [Some(BOB), None] {
        assert_eq!(
            battlefield(&rider.state, viewer),
            battlefield(&forest.state, viewer)
        );
    }
}

#[test]
fn the_opponent_and_a_spectator_see_no_name_oracle_id_or_card_of_the_face_down_permanent() {
    let game = manifest(RIDER, FOREST);
    let rider = definition(RIDER);

    for viewer in [Some(BOB), None] {
        let info = face_down_info(&game, viewer);
        assert_eq!(info.name, FACE_DOWN_NAME);
        assert_eq!(info.oracle_id, "");
        assert_eq!(info.face_down_card, None);
        let shown = format!("{:?}", battlefield(&game.state, viewer));
        assert!(!shown.contains(RIDER));
        assert!(!shown.contains(&rider.oracle_id));
    }
}

#[test]
fn the_controller_sees_the_card_the_face_down_permanent_is() {
    let game = manifest(RIDER, FOREST);
    let rider = definition(RIDER);

    let card = face_down_info(&game, Some(ALICE))
        .face_down_card
        .expect("the controller sees the card");

    assert_eq!(card.object_id, game.face_down as i64);
    assert_eq!(card.name, RIDER);
    assert_eq!(card.oracle_id, rider.oracle_id);
}

#[test]
fn a_manifested_noncreature_card_shows_to_its_controller() {
    let game = manifest(FOREST, RIDER);

    let card = face_down_info(&game, Some(ALICE))
        .face_down_card
        .expect("the controller sees the card");

    assert_eq!(card.name, FOREST);
    assert_eq!(face_down_info(&game, Some(BOB)).face_down_card, None);
}
