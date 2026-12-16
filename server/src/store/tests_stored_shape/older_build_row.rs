//! `fixtures/embedded_definitions.json` is the row that the build at commit
//! `ebddfb1` writes for the game of `fixture`. That commit is the parent of
//! `19304c0` (`Store registry cards by name`), so it knows only the
//! embedded shape. The tests that load `EMBEDDED_ROW` therefore show that
//! this build reads and writes back a row of an older build.
//!
//! To write the file again, check that commit out with `git worktree add`
//! and build the game there with the steps of `fixture`. Serialize the
//! state to a `serde_json::Value`, and write `serde_json::to_string_pretty`
//! of the value with a line feed after it. The file is that output byte
//! for byte.
//!
//! A build that stores cards by name wrote the six rows in
//! `embedded_rows`. The test here ties them to the row of the older build:
//! a field that build wrote must be in each of them.

use std::collections::BTreeSet;

use serde_json::Value;

use super::embedded_rows::{fields, DEFINITION_FIELD, OBJECTS_FIELD, ROWS};
use super::EMBEDDED_ROW;

const OTHER_FACE_FIELD: &str = "other_face";

fn cards(row: &Value) -> impl Iterator<Item = &Value> {
    row[OBJECTS_FIELD]
        .as_object()
        .expect("objects is a map")
        .values()
}

fn definitions(row: &Value) -> impl Iterator<Item = &Value> {
    cards(row).flat_map(|card| {
        [&card[DEFINITION_FIELD], &card[OTHER_FACE_FIELD]]
            .into_iter()
            .filter(|face| !face.is_null())
    })
}

/// The fields that every one of `objects` has.
fn shared_fields<'a>(objects: impl Iterator<Item = &'a Value>) -> BTreeSet<&'a String> {
    objects
        .map(fields)
        .reduce(|shared, next| shared.intersection(&next).copied().collect())
        .expect("the row holds at least one")
}

fn missing<'a>(older: &BTreeSet<&'a String>, newer: &BTreeSet<&String>) -> Vec<&'a String> {
    older
        .iter()
        .filter(|field| !newer.contains(*field))
        .copied()
        .collect()
}

#[test]
fn each_row_a_newer_build_wrote_has_every_field_the_older_build_wrote() {
    let older: Value = serde_json::from_str(EMBEDDED_ROW).expect("the fixture is JSON");
    let older_cards = shared_fields(cards(&older));
    let older_definitions = shared_fields(definitions(&older));
    assert!(!older_cards.is_empty() && !older_definitions.is_empty());

    for fixture in &ROWS {
        let row = fixture.value();

        let none: Vec<&String> = Vec::new();
        assert_eq!(
            missing(&fields(&older), &fields(&row)),
            none,
            "{}",
            fixture.name
        );
        assert_eq!(
            missing(&older_cards, &shared_fields(cards(&row))),
            none,
            "{}: a card",
            fixture.name
        );
        assert_eq!(
            missing(&older_definitions, &shared_fields(definitions(&row))),
            none,
            "{}: a definition",
            fixture.name
        );
    }
}
