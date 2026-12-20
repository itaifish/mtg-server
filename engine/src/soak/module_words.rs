//! Finds a module name inside a path segment, so a variant such as
//! `ReanimatorPersist` cannot carry a deck family into a card's vector.

use std::mem::take;

/// The lowercase word parts of `word`. A part ends at each character that is
/// not a letter or a digit, and before each uppercase letter that follows a
/// lowercase letter or a digit: `GainControl_2` is `gain`, `control`, `2`.
pub fn word_parts(word: &str) -> Vec<String> {
    let mut parts = vec![];
    let mut part = String::new();
    let mut previous: Option<char> = None;
    for character in word.chars() {
        let boundary = !character.is_alphanumeric()
            || (character.is_uppercase()
                && previous
                    .is_some_and(|previous| previous.is_lowercase() || previous.is_numeric()));
        if boundary && !part.is_empty() {
            parts.push(take(&mut part));
        }
        if character.is_alphanumeric() {
            part.extend(character.to_lowercase());
        }
        previous = Some(character);
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// The first of `names` whose word parts appear, in order and next to each
/// other, among the word parts of `word`.
pub fn module_within<'name>(
    word: &str,
    names: impl IntoIterator<Item = &'name str>,
) -> Option<&'name str> {
    let parts = word_parts(word);
    names.into_iter().find(|name| {
        let name_parts = word_parts(name);
        !name_parts.is_empty()
            && parts
                .windows(name_parts.len())
                .any(|window| window == name_parts.as_slice())
    })
}
