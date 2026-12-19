//! Serde for a map whose keys are not strings. JSON object keys must be
//! strings, so a key such as `Keyword::Protection("black")` or
//! `(ObjectId, usize)` cannot be written as one. The map is written as a list
//! of `[key, value]` pairs instead. Reading also accepts a JSON object, which
//! can hold only keys that are written as strings.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Deserialize)]
#[serde(untagged, bound = "K: DeserializeOwned + Ord, V: DeserializeOwned")]
enum StoredMap<K, V> {
    Pairs(Vec<(K, V)>),
    Object(BTreeMap<K, V>),
}

pub fn serialize<K, V, S>(map: &BTreeMap<K, V>, serializer: S) -> Result<S::Ok, S::Error>
where
    K: Serialize,
    V: Serialize,
    S: Serializer,
{
    serializer.collect_seq(map)
}

pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
where
    K: DeserializeOwned + Ord,
    V: DeserializeOwned,
    D: Deserializer<'de>,
{
    Ok(match StoredMap::deserialize(deserializer)? {
        StoredMap::Pairs(pairs) => pairs.into_iter().collect(),
        StoredMap::Object(object) => object,
    })
}
