//! Serde for a card in a stored row. The row has two shapes.
//!
//! - `WriteShape::Embedded`: every card holds its definition in full and
//!   writes every field. A build from before cards were stored by name can
//!   read it.
//! - `WriteShape::ByName`: a card whose definition the registry holds under
//!   the same name stores that name. A face of a card counts, so a
//!   transformed card stores both faces by name. A definition that an
//!   effect changed, or a token, is stored in full. Fields with their
//!   starting value are left out.
//!
//! Reading accepts both shapes whatever the write shape is.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{LazyLock, OnceLock};

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use thiserror::Error as ThisError;

use super::CardDefinition;
use crate::cards::{registry_cards, RetiredName, Retirement, RETIRED};

/// The environment variable that turns on `WriteShape::ByName`.
pub const STORE_CARDS_BY_NAME_ENV_VAR: &str = "STORE_CARDS_BY_NAME";

const EXPECTING: &str = "a card name or a card definition";

const SWITCH_VALUES: [(&str, WriteShape); 2] = [
    ("true", WriteShape::ByName),
    ("false", WriteShape::Embedded),
];

/// FNV-1a, 64 bits. The standard library hasher may change between Rust
/// versions, and a fingerprint is compared across builds.
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
/// Ends a name or a value in the fingerprint input, so that two inputs
/// with the same bytes and different boundaries hash differently.
const FINGERPRINT_SEPARATOR: u8 = 0;
const ARRAY_START: &[u8] = b"[";
const ARRAY_END: &[u8] = b"]";
const OBJECT_START: &[u8] = b"{";
const OBJECT_END: &[u8] = b"}";

/// How a card is written to a stored row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WriteShape {
    #[default]
    Embedded,
    ByName,
}

#[derive(Debug, ThisError, PartialEq, Eq)]
#[error("{0:?} is neither true nor false")]
pub struct InvalidWriteShape(String);

impl WriteShape {
    /// `value` is the content of `STORE_CARDS_BY_NAME`, if the variable is
    /// set.
    pub fn parse(value: Option<&str>) -> Result<Self, InvalidWriteShape> {
        let Some(value) = value else {
            return Ok(Self::default());
        };
        SWITCH_VALUES
            .iter()
            .find(|(text, _)| *text == value.trim())
            .map(|(_, shape)| *shape)
            .ok_or_else(|| InvalidWriteShape(value.to_string()))
    }
}

static WRITE_SHAPE: OnceLock<WriteShape> = OnceLock::new();

/// Sets the shape this process writes. The first call wins, so the server
/// calls it once at startup, before it writes a row.
pub fn set_write_shape(shape: WriteShape) {
    WRITE_SHAPE.get_or_init(|| shape);
}

#[cfg(not(any(test, feature = "test-support")))]
fn write_shape() -> WriteShape {
    WRITE_SHAPE.get().copied().unwrap_or_default()
}

#[cfg(any(test, feature = "test-support"))]
fn write_shape() -> WriteShape {
    test_shape::current().unwrap_or_else(|| WRITE_SHAPE.get().copied().unwrap_or_default())
}

/// Whether a card field with its starting value is left out of the row.
pub(super) fn omits_defaults() -> bool {
    write_shape() == WriteShape::ByName
}

/// A definition that a name in a stored row loads as, and its JSON, which
/// a definition must match exactly to be stored under that name.
struct Face {
    definition: Cow<'static, CardDefinition>,
    json: Value,
}

impl Face {
    fn new(definition: Cow<'static, CardDefinition>) -> Self {
        let json = serde_json::to_value(definition.as_ref()).expect("a card serializes");
        Self { definition, json }
    }
}

/// The definitions a stored row can hold by name.
pub(crate) struct Faces {
    by_name: BTreeMap<&'static str, Face>,
    fingerprint: String,
}

impl Faces {
    /// Every front face of `cards`, then every back face, then every
    /// retired name. The first definition under a name keeps it, and
    /// `cards` is in the same order in every process, so every process
    /// loads a name as the same definition.
    pub(crate) fn build(cards: &'static [CardDefinition], retired: &'static [RetiredName]) -> Self {
        let mut by_name = BTreeMap::new();
        let backs = cards.iter().filter_map(|front| front.back_face.as_deref());
        for face in cards.iter().chain(backs) {
            by_name
                .entry(face.name.as_str())
                .or_insert_with(|| Face::new(Cow::Borrowed(face)));
        }
        for entry in retired {
            let definition = match entry.retirement {
                Retirement::RenamedTo(name) => {
                    by_name.get(name).map(|face| face.definition.clone())
                }
                Retirement::Removed(definition) => Some(Cow::Owned(definition())),
            };
            if let Some(definition) = definition {
                by_name
                    .entry(entry.name)
                    .or_insert_with(|| Face::new(definition));
            }
        }
        let fingerprint = fingerprint(&by_name);
        Self {
            by_name,
            fingerprint,
        }
    }

    /// The name to store in place of `definition`, if reading the name
    /// back gives the same definition.
    pub(crate) fn stored_name(&self, definition: &CardDefinition) -> Option<&'static str> {
        let (name, face) = self.by_name.get_key_value(definition.name.as_str())?;
        let json = serde_json::to_value(definition).ok()?;
        (json == face.json).then_some(*name)
    }

    pub(crate) fn load(&self, name: &str) -> Option<CardDefinition> {
        self.by_name
            .get(name)
            .map(|face| face.definition.as_ref().clone())
    }

    /// Changes when a name is added or removed, or when the definition
    /// under a name changes.
    pub(crate) fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

fn hash_bytes(hash: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .chain([&FINGERPRINT_SEPARATOR])
        .fold(hash, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
        })
}

/// Hashes `value` with the keys of each object sorted, so the result does
/// not depend on the order a map was filled in.
fn hash_json(hash: u64, value: &Value) -> u64 {
    match value {
        Value::Array(items) => {
            let hash = items
                .iter()
                .fold(hash_bytes(hash, ARRAY_START), |hash, item| {
                    hash_json(hash, item)
                });
            hash_bytes(hash, ARRAY_END)
        }
        Value::Object(fields) => {
            let mut fields: Vec<(&String, &Value)> = fields.iter().collect();
            fields.sort_unstable_by_key(|(key, _)| *key);
            let hash = fields
                .into_iter()
                .fold(hash_bytes(hash, OBJECT_START), |hash, (key, value)| {
                    hash_json(hash_bytes(hash, key.as_bytes()), value)
                });
            hash_bytes(hash, OBJECT_END)
        }
        scalar => hash_bytes(hash, scalar.to_string().as_bytes()),
    }
}

fn fingerprint(by_name: &BTreeMap<&'static str, Face>) -> String {
    let hash = by_name.iter().fold(FNV_OFFSET_BASIS, |hash, (name, face)| {
        hash_json(hash_bytes(hash, name.as_bytes()), &face.json)
    });
    format!("{hash:016x}")
}

static FACES: LazyLock<Faces> = LazyLock::new(|| Faces::build(registry_cards(), &RETIRED));

/// The fingerprint of the card registry that wrote a row by name. A row
/// with every definition embedded has none, because it names no registry
/// card.
///
/// Serializing writes the fingerprint of the registry of this build,
/// whatever the value holds, because the names in the row it writes are
/// read against this registry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryStamp(Option<String>);

impl RegistryStamp {
    /// Whether the row was saved by a build whose registry differs from
    /// this one. A name in the row may then load as another definition
    /// than the one the game was played with.
    pub fn differs_from_registry(&self) -> bool {
        self.0
            .as_deref()
            .is_some_and(|saved| saved != FACES.fingerprint())
    }

    pub(crate) fn is_omitted(&self) -> bool {
        write_shape() == WriteShape::Embedded
    }
}

impl Serialize for RegistryStamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(FACES.fingerprint())
    }
}

impl<'de> Deserialize<'de> for RegistryStamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Option::<String>::deserialize(deserializer).map(Self)
    }
}

pub(crate) fn serialize<S: Serializer>(
    definition: &CardDefinition,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let name = match write_shape() {
        WriteShape::ByName => FACES.stored_name(definition),
        WriteShape::Embedded => None,
    };
    match name {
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
            .load(name)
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

#[cfg(any(test, feature = "test-support"))]
pub mod test_shape;
#[cfg(test)]
mod tests_faces;
#[cfg(test)]
mod tests_registry;
#[cfg(test)]
mod tests_retired_rules;
#[cfg(test)]
mod tests_two_deploys;
#[cfg(test)]
mod tests_write_shape;
