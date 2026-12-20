//! Card definitions in a stored row. With the write switch on: registry
//! cards by name and everything else in full. With it off: every definition
//! in full. Rows of both shapes load either way.

use serde_json::Value;

use mtg_engine::cards::card_by_name;
use mtg_engine::cards::tokens::treasure;
use mtg_engine::game::card::{write_as, CardDefinition, CardInstance, ObjectId, WriteShape};
use mtg_engine::game::counter::CounterType;
use mtg_engine::game::state::tests_helper::{
    add_creature, add_object, add_to_hand, two_player_game,
};
use mtg_engine::game::state::GameState;

mod embedded_rows;
mod first_id;
mod older_build_row;
mod write_switch;

const ALICE: &str = "alice";
const BOLT: &str = "Lightning Bolt";
const MOUNTAIN: &str = "Mountain";
const AJANI: &str = "Ajani, Nacatl Pariah";
const CHANGED_CARD: &str = "Grizzly Bears";
const CHANGED_POWER: i32 = 5;
const COUNTERS: u32 = 2;
const DAMAGE: u32 = 1;
/// The row a build from before definitions were stored by name writes for
/// the game of `fixture`. `older_build_row` says how the file was made.
const EMBEDDED_ROW: &str = include_str!("fixtures/embedded_definitions.json");

struct Fixture {
    state: GameState,
    bolt: ObjectId,
    ajani: ObjectId,
    test_creature: ObjectId,
    treasure: ObjectId,
    changed: ObjectId,
}

fn registry_card(name: &str) -> CardDefinition {
    card_by_name(name).expect("a registry card").clone()
}

fn battlefield_card(state: &mut GameState, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, ALICE, definition);
    state.battlefield.insert(id);
    id
}

fn card_mut(state: &mut GameState, id: ObjectId) -> &mut CardInstance {
    state.objects.get_mut(&id).expect("the object exists")
}

fn fixture() -> Fixture {
    let mut state = two_player_game();
    let bolt = add_to_hand(&mut state, BOLT, ALICE);
    add_to_hand(&mut state, MOUNTAIN, ALICE);
    let ajani = battlefield_card(&mut state, registry_card(AJANI));
    card_mut(&mut state, ajani).transform();
    card_mut(&mut state, ajani).tapped = true;
    let test_creature = add_creature(&mut state, ALICE, 2, 2);
    card_mut(&mut state, test_creature).damage_marked = DAMAGE;
    card_mut(&mut state, test_creature).add_counters(CounterType::plus_one_plus_one(), COUNTERS);
    let treasure = battlefield_card(&mut state, CardDefinition::from(treasure()));
    let mut changed_definition = registry_card(CHANGED_CARD);
    changed_definition.power = Some(CHANGED_POWER);
    let changed = battlefield_card(&mut state, changed_definition);
    Fixture {
        state,
        bolt,
        ajani,
        test_creature,
        treasure,
        changed,
    }
}

fn row(state: &GameState) -> Value {
    serde_json::to_value(state).expect("the state serializes")
}

fn load(row: Value) -> GameState {
    serde_json::from_value(row).expect("the row loads")
}

fn stored_object(row: &Value, id: ObjectId) -> &Value {
    &row["objects"][id.to_string()]
}

fn definition_json(definition: &CardDefinition) -> Value {
    serde_json::to_value(definition).expect("the definition serializes")
}

#[test]
fn registry_cards_and_their_faces_are_stored_by_name() {
    let _by_name = write_as(WriteShape::ByName);
    let fixture = fixture();

    let row = row(&fixture.state);

    assert_eq!(stored_object(&row, fixture.bolt)["definition"], BOLT);
    let ajani = &fixture.state.objects[&fixture.ajani];
    let ajani_row = stored_object(&row, fixture.ajani);
    assert_eq!(ajani_row["definition"], ajani.definition.name.as_str());
    assert_eq!(ajani_row["other_face"], AJANI);
}

#[test]
fn tokens_unknown_cards_and_changed_definitions_are_stored_in_full() {
    let _by_name = write_as(WriteShape::ByName);
    let fixture = fixture();

    let row = row(&fixture.state);

    for id in [fixture.test_creature, fixture.treasure, fixture.changed] {
        let definition = &fixture.state.objects[&id].definition;
        assert_eq!(
            stored_object(&row, id)["definition"],
            definition_json(definition),
            "object {id} is not stored in full"
        );
    }
}

#[test]
fn a_loaded_row_has_the_same_definitions_and_state() {
    let _by_name = write_as(WriteShape::ByName);
    let fixture = fixture();

    let loaded = load(row(&fixture.state));

    assert_eq!(row(&loaded), row(&fixture.state));
    for (id, card) in &fixture.state.objects {
        let loaded_card = &loaded.objects[id];
        assert_eq!(
            definition_json(&loaded_card.definition),
            definition_json(&card.definition)
        );
        assert_eq!(
            loaded_card.other_face.as_deref().map(definition_json),
            card.other_face.as_deref().map(definition_json)
        );
        assert_eq!(loaded_card.summoning_sick, card.summoning_sick);
        assert_eq!(loaded_card.keywords, card.keywords);
    }
}

#[test]
fn a_row_with_embedded_definitions_loads() {
    let embedded: Value = serde_json::from_str(EMBEDDED_ROW).expect("the fixture is JSON");

    let loaded = load(embedded.clone());

    let objects = embedded["objects"].as_object().expect("objects is a map");
    assert_eq!(loaded.objects.len(), objects.len());
    for (id, object) in objects {
        let card = &loaded.objects[&id.parse::<ObjectId>().expect("a numeric id")];
        assert_eq!(definition_json(&card.definition), object["definition"]);
        assert_eq!(
            card.other_face.as_deref().map(definition_json),
            Some(&object["other_face"])
                .filter(|face| !face.is_null())
                .cloned()
        );
        assert_eq!(card.tapped, object["tapped"]);
        assert_eq!(card.damage_marked, object["damage_marked"]);
        assert_eq!(card.transformed, object["transformed"]);
    }
    assert_eq!(load(row(&loaded)).objects.len(), objects.len());
}

#[test]
fn an_unknown_card_name_does_not_load() {
    let fixture = fixture();
    let mut row = row(&fixture.state);
    row["objects"][fixture.bolt.to_string()]["definition"] = "No Such Card".into();

    let error = serde_json::from_value::<GameState>(row).expect_err("an unknown name fails");

    assert!(error.to_string().contains("No Such Card"), "{error}");
}
