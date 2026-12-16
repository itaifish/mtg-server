use serde_json::{json, Value};

use super::diff::{first_difference, Difference};

const LONG_TEXT_CHARS: usize = 500;
const MAX_LINE_CHARS: usize = 300;

fn difference(path: &str, replayed: Option<Value>, stored: Option<Value>) -> Option<Difference> {
    Some(Difference {
        path: path.to_string(),
        replayed,
        stored,
    })
}

#[test]
fn equal_values_have_no_difference() {
    let state = json!({"players": [{"life_total": 20}], "stack": [], "name": null});

    assert_eq!(first_difference(&state, &state.clone()), None);
}

#[test]
fn the_path_names_the_field_inside_objects_and_arrays() {
    let replayed = json!({"players": [{"life_total": 20}, {"life_total": 18}]});
    let stored = json!({"players": [{"life_total": 20}, {"life_total": 17}]});

    assert_eq!(
        first_difference(&replayed, &stored),
        difference("players[1].life_total", Some(json!(18)), Some(json!(17)))
    );
}

#[test]
fn the_first_difference_is_the_first_key_in_sorted_order() {
    let replayed = json!({"turn_number": 4, "active_player_index": 0});
    let stored = json!({"turn_number": 5, "active_player_index": 1});

    assert_eq!(
        first_difference(&replayed, &stored),
        difference("active_player_index", Some(json!(0)), Some(json!(1)))
    );
}

#[test]
fn a_field_on_one_side_only_is_absent_on_the_other() {
    let replayed = json!({"objects": {"7": {"tapped": true}}});
    let stored = json!({"objects": {"7": {}}});

    assert_eq!(
        first_difference(&replayed, &stored),
        difference("objects.7.tapped", Some(json!(true)), None)
    );
    assert_eq!(
        first_difference(&stored, &replayed),
        difference("objects.7.tapped", None, Some(json!(true)))
    );
}

#[test]
fn a_longer_array_differs_at_its_first_extra_element() {
    let replayed = json!({"battlefield": [3, 4]});
    let stored = json!({"battlefield": [3, 4, 9]});

    assert_eq!(
        first_difference(&replayed, &stored),
        difference("battlefield[2]", None, Some(json!(9)))
    );
}

#[test]
fn values_of_different_kinds_differ_where_they_are() {
    let replayed = json!({"combat": null});
    let stored = json!({"combat": {"attackers": []}});

    assert_eq!(
        first_difference(&replayed, &stored),
        difference("combat", Some(Value::Null), Some(json!({"attackers": []})))
    );
}

#[test]
fn a_difference_reads_as_the_path_and_both_values() {
    let found = first_difference(&json!({"turn_number": 4}), &json!({})).expect("they differ");

    assert_eq!(
        found.to_string(),
        "turn_number: replayed 4, stored (absent)"
    );
}

#[test]
fn a_long_value_is_cut_and_states_that_are_not_objects_have_a_path() {
    let long = "x".repeat(LONG_TEXT_CHARS);

    let line = first_difference(&json!(long), &json!(1))
        .expect("they differ")
        .to_string();

    assert!(
        line.starts_with("(the whole state): replayed \"xxx"),
        "{line}"
    );
    assert!(line.ends_with("..., stored 1"), "{line}");
    assert!(line.chars().count() < MAX_LINE_CHARS, "{line}");
}
