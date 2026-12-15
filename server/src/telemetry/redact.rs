use std::mem;

pub const REDACTED: &str = "[redacted]";

/// A log field whose name contains one of these words is written as
/// `REDACTED`. Tokens and secrets let a reader take over a seat. Hands,
/// libraries and card names can reveal hidden cards, and the log cannot tell
/// a hidden card from a public one, so it drops every card name.
const SENSITIVE_WORDS: [&str; 12] = [
    "token",
    "tokens",
    "secret",
    "password",
    "hand",
    "hands",
    "library",
    "deck",
    "decklist",
    "sideboard",
    "card",
    "cards",
];

/// Splits `snake_case`, `kebab-case`, `dotted.names` and `camelCase` into
/// lowercase words.
fn words(field_name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut previous_lowercase = false;
    for c in field_name.chars() {
        let separator = !c.is_alphanumeric();
        let camel_boundary = c.is_uppercase() && previous_lowercase;
        if (separator || camel_boundary) && !current.is_empty() {
            words.push(mem::take(&mut current));
        }
        if !separator {
            current.extend(c.to_lowercase());
        }
        previous_lowercase = c.is_lowercase();
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

pub fn is_sensitive(field_name: &str) -> bool {
    words(field_name)
        .iter()
        .any(|word| SENSITIVE_WORDS.contains(&word.as_str()))
}
