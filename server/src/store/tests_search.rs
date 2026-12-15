use super::search::contains_pattern;

#[test]
fn plain_text_is_wrapped_in_wildcards() {
    assert_eq!(contains_pattern("Boros"), "%Boros%");
}

#[test]
fn percent_and_underscore_are_escaped() {
    assert_eq!(contains_pattern("100%_win"), r"%100\%\_win%");
}

#[test]
fn backslash_is_escaped() {
    assert_eq!(contains_pattern(r"c\d"), r"%c\\d%");
}

#[test]
fn empty_search_matches_every_name() {
    assert_eq!(contains_pattern(""), "%%");
}
