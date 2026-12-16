//! The faces and the retired names of the real registry.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::cards::{card_by_name, registry_cards, Retirement, RETIRED};
use crate::game::card::CardDefinition;

use super::{Faces, FACES};

fn json(definition: &CardDefinition) -> Value {
    serde_json::to_value(definition).expect("a card serializes")
}

fn registry_faces() -> impl Iterator<Item = &'static CardDefinition> {
    let cards = registry_cards();
    cards
        .iter()
        .chain(cards.iter().filter_map(|card| card.back_face.as_deref()))
}

// A name in a stored row must mean one definition. Two fronts whose back
// faces share a name with different text would break that.
#[test]
fn no_two_registry_faces_share_a_name_with_different_definitions() {
    let mut by_name: BTreeMap<&str, Value> = BTreeMap::new();
    for face in registry_faces() {
        let definition = json(face);
        let first = by_name
            .entry(face.name.as_str())
            .or_insert(definition.clone());
        assert_eq!(*first, definition, "two faces are named {:?}", face.name);
    }
}

#[test]
fn every_registry_face_is_stored_by_name_and_loads_as_itself() {
    for face in registry_faces() {
        assert_eq!(FACES.stored_name(face), Some(face.name.as_str()));
        let loaded = FACES.load(&face.name).expect("the face loads");
        assert_eq!(json(&loaded), json(face));
    }
}

#[test]
fn no_retired_name_is_the_name_of_a_registry_face() {
    for entry in &RETIRED {
        assert!(
            registry_faces().all(|face| face.name != entry.name),
            "{:?} is retired and in the registry",
            entry.name
        );
    }
}

#[test]
fn every_retired_name_loads() {
    for entry in &RETIRED {
        if let Retirement::RenamedTo(name) = entry.retirement {
            assert!(card_by_name(name).is_some(), "{name:?} is not registered");
        }
        assert!(FACES.load(entry.name).is_some(), "{:?}", entry.name);
    }
}

// A definition holds maps that iterate in a different order in each
// process. The copies here are filled again from JSON, so their maps
// iterate in another order than the maps of the registry.
#[test]
fn the_fingerprint_does_not_depend_on_the_order_a_map_iterates_in() {
    let copies: Vec<CardDefinition> = registry_cards()
        .iter()
        .map(|card| serde_json::from_value(json(card)).expect("a card loads"))
        .collect();

    let rebuilt = Faces::build(Box::leak(copies.into_boxed_slice()), &RETIRED);

    assert_eq!(rebuilt.fingerprint(), FACES.fingerprint());
}
