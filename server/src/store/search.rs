/// The escape character the list query names in its `ESCAPE` clause.
const LIKE_ESCAPE: char = '\\';

const LIKE_WILDCARDS: [char; 2] = ['%', '_'];

/// An `ILIKE` pattern that matches names containing `search` as literal
/// text, so that a `%` or `_` the player typed is not a wildcard.
pub fn contains_pattern(search: &str) -> String {
    let mut pattern = String::with_capacity(search.len() + 2);
    pattern.push('%');
    for c in search.chars() {
        if c == LIKE_ESCAPE || LIKE_WILDCARDS.contains(&c) {
            pattern.push(LIKE_ESCAPE);
        }
        pattern.push(c);
    }
    pattern.push('%');
    pattern
}
