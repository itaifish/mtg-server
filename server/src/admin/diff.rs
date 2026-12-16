use std::collections::BTreeSet;
use std::fmt;

use serde_json::Value;

const ABSENT: &str = "(absent)";
const WHOLE_STATE: &str = "(the whole state)";
const MAX_VALUE_CHARS: usize = 120;
const CUT_MARK: &str = "...";

/// The first place where two states differ, and what each holds there.
/// `None` on a side means that side has no such field or element.
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    pub path: String,
    pub replayed: Option<Value>,
    pub stored: Option<Value>,
}

impl fmt::Display for Difference {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(
            formatter,
            "{}: replayed {}, stored {}",
            self.path,
            shown(self.replayed.as_ref()),
            shown(self.stored.as_ref())
        )
    }
}

fn shown(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return ABSENT.to_string();
    };
    let text = value.to_string();
    if text.chars().count() <= MAX_VALUE_CHARS {
        return text;
    }
    let kept: String = text.chars().take(MAX_VALUE_CHARS).collect();
    format!("{kept}{CUT_MARK}")
}

enum Segment {
    Key(String),
    Index(usize),
}

fn path_text(path: &[Segment]) -> String {
    if path.is_empty() {
        return WHOLE_STATE.to_string();
    }
    let mut text = String::new();
    for segment in path {
        match segment {
            Segment::Key(key) if text.is_empty() => text.push_str(key),
            Segment::Key(key) => {
                text.push('.');
                text.push_str(key);
            }
            Segment::Index(index) => text.push_str(&format!("[{index}]")),
        }
    }
    text
}

/// Walks both values with object keys in sorted order and returns the first
/// field or element that differs.
pub fn first_difference(replayed: &Value, stored: &Value) -> Option<Difference> {
    difference_at(&mut Vec::new(), replayed, stored)
}

fn difference_at(path: &mut Vec<Segment>, replayed: &Value, stored: &Value) -> Option<Difference> {
    match (replayed, stored) {
        (Value::Object(replayed), Value::Object(stored)) => {
            let keys: BTreeSet<&String> = replayed.keys().chain(stored.keys()).collect();
            keys.into_iter().find_map(|key| {
                path.push(Segment::Key(key.clone()));
                let found = difference_of_sides(path, replayed.get(key), stored.get(key));
                path.pop();
                found
            })
        }
        (Value::Array(replayed), Value::Array(stored)) => (0..replayed.len().max(stored.len()))
            .find_map(|index| {
                path.push(Segment::Index(index));
                let found = difference_of_sides(path, replayed.get(index), stored.get(index));
                path.pop();
                found
            }),
        _ if replayed == stored => None,
        _ => Some(Difference {
            path: path_text(path),
            replayed: Some(replayed.clone()),
            stored: Some(stored.clone()),
        }),
    }
}

fn difference_of_sides(
    path: &mut Vec<Segment>,
    replayed: Option<&Value>,
    stored: Option<&Value>,
) -> Option<Difference> {
    match (replayed, stored) {
        (Some(replayed), Some(stored)) => difference_at(path, replayed, stored),
        (None, None) => None,
        _ => Some(Difference {
            path: path_text(path),
            replayed: replayed.cloned(),
            stored: stored.cloned(),
        }),
    }
}
