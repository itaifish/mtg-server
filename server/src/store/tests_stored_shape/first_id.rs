//! CR 400.7: `first_id` in both stored shapes. A row leaves the key out until
//! the card has a new id, so rows saved before the field existed read and
//! write back unchanged.

use mtg_engine::game::card::{write_as, WriteShape};
use serde_json::{Map, Value};

use super::{card_mut, fixture, load, row, stored_object};

const FIRST_ID: &str = "first_id";
const SHAPES: [WriteShape; 2] = [WriteShape::Embedded, WriteShape::ByName];

fn object_mut(row: &mut Value, id: u64) -> &mut Map<String, Value> {
    row["objects"][id.to_string()]
        .as_object_mut()
        .expect("the object is stored as a map")
}

#[test]
fn a_card_with_no_first_id_is_stored_without_the_key() {
    for shape in SHAPES {
        let _shape = write_as(shape);
        let fixture = fixture();

        let stored = row(&fixture.state);

        for id in fixture.state.objects.keys() {
            assert!(
                stored_object(&stored, *id).get(FIRST_ID).is_none(),
                "{shape:?} object {id}"
            );
        }
    }
}

#[test]
fn a_row_without_the_key_reads_back_as_none() {
    for shape in SHAPES {
        let _shape = write_as(shape);
        let fixture = fixture();
        let mut stored = row(&fixture.state);
        object_mut(&mut stored, fixture.bolt).remove(FIRST_ID);

        let loaded = load(stored);

        assert_eq!(loaded.objects[&fixture.bolt].first_id, None, "{shape:?}");
        assert_eq!(loaded.objects[&fixture.bolt].copy_key(), fixture.bolt);
    }
}

#[test]
fn a_set_first_id_round_trips() {
    for shape in SHAPES {
        let _shape = write_as(shape);
        let mut fixture = fixture();
        let first = fixture.state.new_object_id();
        card_mut(&mut fixture.state, fixture.bolt).first_id = Some(first);

        let stored = row(&fixture.state);
        let loaded = load(stored.clone());

        assert_eq!(
            stored_object(&stored, fixture.bolt)[FIRST_ID],
            first,
            "{shape:?}"
        );
        assert_eq!(
            loaded.objects[&fixture.bolt].first_id,
            Some(first),
            "{shape:?}"
        );
        assert_eq!(row(&loaded), stored, "{shape:?}");
    }
}
