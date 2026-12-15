use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::card::ObjectId;
use super::keyword::Keyword;
use super::map_as_pairs;

const PROTECTION_COLOR: &str = "black";
const WARD_COST: u32 = 2;
const SOURCE: ObjectId = 7;
const ABILITY_INDEX: usize = 1;
const TIMESTAMP: u64 = 40;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Keywords {
    #[serde(with = "map_as_pairs")]
    counts: BTreeMap<Keyword, u32>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Batches {
    #[serde(with = "map_as_pairs")]
    seen: BTreeMap<(ObjectId, usize), u64>,
}

#[test]
fn keywords_with_a_parameter_round_trip_through_json() {
    let keywords = Keywords {
        counts: BTreeMap::from([
            (Keyword::Protection(PROTECTION_COLOR.into()), 1),
            (Keyword::Ward(WARD_COST), 1),
            (Keyword::Flying, 2),
        ]),
    };
    let stored = serde_json::to_value(&keywords).unwrap();
    assert_eq!(
        serde_json::from_value::<Keywords>(stored).unwrap(),
        keywords
    );
}

#[test]
fn tuple_keys_round_trip_through_json() {
    let batches = Batches {
        seen: BTreeMap::from([((SOURCE, ABILITY_INDEX), TIMESTAMP)]),
    };
    let stored = serde_json::to_value(&batches).unwrap();
    assert_eq!(
        stored,
        json!({ "seen": [[[SOURCE, ABILITY_INDEX], TIMESTAMP]] })
    );
    assert_eq!(serde_json::from_value::<Batches>(stored).unwrap(), batches);
}

#[test]
fn a_json_object_with_string_keys_still_reads() {
    let keywords: Keywords = serde_json::from_value(json!({ "counts": { "Flying": 1 } })).unwrap();
    assert_eq!(keywords.counts, BTreeMap::from([(Keyword::Flying, 1)]));
}
