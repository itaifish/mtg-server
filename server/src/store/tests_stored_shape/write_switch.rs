//! The write switch: off, a row has the shape the server saved before
//! definitions were stored by name, so a build from before can read it.

use mtg_engine::game::card::{write_as, WriteShape};
use serde_json::Value;

use super::embedded_rows::{embedded_row, first_loss, ROWS};
use super::{fixture, load, row, stored_object, AJANI, BOLT, EMBEDDED_ROW};

const REGISTRY_FIELD: &str = "card_registry";
const OTHER_REGISTRY: &str = "0000000000000000";

fn by_name_row() -> Value {
    let _by_name = write_as(WriteShape::ByName);
    row(&fixture().state)
}

#[test]
fn with_the_switch_off_a_row_embeds_every_definition_and_writes_every_field() {
    let fixture = fixture();

    let stored = row(&fixture.state);

    assert_eq!(stored, embedded_row(&fixture.state));
    assert!(stored_object(&stored, fixture.bolt)["definition"].is_object());
    assert!(stored_object(&stored, fixture.ajani)["other_face"].is_object());
    assert!(stored.get(REGISTRY_FIELD).is_none());
}

#[test]
fn with_the_switch_off_a_row_saved_before_the_change_is_written_back_in_its_shape() {
    for fixture in &ROWS {
        let saved = fixture.value();
        let loaded = load(saved.clone());

        let stored = row(&loaded);

        assert_eq!(stored, embedded_row(&loaded), "{}", fixture.name);
        assert_eq!(first_loss(&saved, &stored, ""), None, "{}", fixture.name);
    }
}

#[test]
fn with_the_switch_off_the_row_of_the_first_fixture_is_written_back_with_nothing_lost() {
    let saved: Value = serde_json::from_str(EMBEDDED_ROW).expect("the fixture is JSON");

    let stored = row(&load(saved.clone()));

    assert_eq!(first_loss(&saved, &stored, ""), None);
}

#[test]
fn with_the_switch_on_a_row_stores_names_and_the_registry_fingerprint() {
    let fixture = fixture();

    let stored = by_name_row();

    assert_eq!(stored_object(&stored, fixture.bolt)["definition"], BOLT);
    assert_eq!(stored_object(&stored, fixture.ajani)["other_face"], AJANI);
    assert!(stored[REGISTRY_FIELD].is_string());
    assert!(stored_object(&stored, fixture.bolt).get("tapped").is_none());
}

// The rollout: a task with the switch off reads a row that a task with the
// switch on wrote, and writes it in the embedded shape.
#[test]
fn a_row_stored_by_name_loads_with_the_switch_off_and_is_written_embedded() {
    let fixture = fixture();

    let loaded = load(by_name_row());

    assert_eq!(row(&loaded), embedded_row(&fixture.state));
}

#[test]
fn a_row_stored_by_name_by_this_registry_has_its_fingerprint() {
    let loaded = load(by_name_row());

    assert!(!loaded.card_registry.differs_from_registry());
}

#[test]
fn a_row_stored_by_name_by_another_registry_is_told_apart() {
    let mut stored = by_name_row();
    stored[REGISTRY_FIELD] = OTHER_REGISTRY.into();

    let loaded = load(stored);

    assert!(loaded.card_registry.differs_from_registry());
}

#[test]
fn a_row_with_embedded_definitions_names_no_registry() {
    let loaded = load(row(&fixture().state));

    assert!(!loaded.card_registry.differs_from_registry());
}
