//! Serde for a card definition that is stored by name when the card
//! registry holds the same definition under that name. A face of a card
//! counts, so a transformed card stores both faces by name. A definition
//! that an effect changed, or a token, is stored in full.
//!
//! Reading accepts a name or a full definition, so rows saved with every
//! definition embedded still load.

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::CardDefinition;
use crate::cards::{all_card_names, card_by_name};

const EXPECTING: &str = "a card name or a card definition";

/// A registry definition and its JSON, which a definition must match
/// exactly to be stored by name.
struct Face {
    definition: &'static CardDefinition,
    json: Value,
}

impl Face {
    fn new(definition: &'static CardDefinition) -> Self {
        let json = serde_json::to_value(definition).expect("a registry card serializes");
        Self { definition, json }
    }
}

/// Every front face in the registry, and every back face whose name no
/// front face has.
static FACES: LazyLock<HashMap<&'static str, Face>> = LazyLock::new(|| {
    let fronts: Vec<&'static CardDefinition> = all_card_names()
        .into_iter()
        .filter_map(card_by_name)
        .collect();
    let mut faces: HashMap<&'static str, Face> = fronts
        .iter()
        .map(|front| (front.name.as_str(), Face::new(front)))
        .collect();
    for back in fronts.iter().filter_map(|front| front.back_face.as_deref()) {
        faces
            .entry(back.name.as_str())
            .or_insert_with(|| Face::new(back));
    }
    faces
});

/// The name to store in place of `definition`, if reading the name back
/// gives the same definition.
fn registry_name(definition: &CardDefinition) -> Option<&str> {
    let face = FACES.get(definition.name.as_str())?;
    let json = serde_json::to_value(definition).ok()?;
    (json == face.json).then_some(face.definition.name.as_str())
}

pub(crate) fn serialize<S: Serializer>(
    definition: &CardDefinition,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match registry_name(definition) {
        Some(name) => serializer.serialize_str(name),
        None => definition.serialize(serializer),
    }
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<CardDefinition, D::Error> {
    deserializer.deserialize_any(DefinitionVisitor)
}

struct DefinitionVisitor;

impl<'de> Visitor<'de> for DefinitionVisitor {
    type Value = CardDefinition;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(EXPECTING)
    }

    fn visit_str<E: Error>(self, name: &str) -> Result<CardDefinition, E> {
        FACES
            .get(name)
            .map(|face| face.definition.clone())
            .ok_or_else(|| E::custom(format!("no card in the registry is named {name:?}")))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<CardDefinition, A::Error> {
        CardDefinition::deserialize(MapAccessDeserializer::new(map))
    }
}

struct Stored<'a>(&'a CardDefinition);

impl Serialize for Stored<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serialize(self.0, serializer)
    }
}

struct Loaded(CardDefinition);

impl<'de> Deserialize<'de> for Loaded {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserialize(deserializer).map(Loaded)
    }
}

pub(crate) fn serialize_face<S: Serializer>(
    face: &Option<Box<CardDefinition>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    face.as_deref().map(Stored).serialize(serializer)
}

pub(crate) fn deserialize_face<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Box<CardDefinition>>, D::Error> {
    Ok(Option::<Loaded>::deserialize(deserializer)?.map(|loaded| Box::new(loaded.0)))
}
