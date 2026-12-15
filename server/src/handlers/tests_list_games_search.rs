use std::iter::repeat_n;

use mtg_server_sdk::input::list_games_input::Search;

const MAX_SEARCH_LENGTH: usize = 64;
const SEARCH_CHARACTER: char = 'a';

fn search_of_length(length: usize) -> String {
    repeat_n(SEARCH_CHARACTER, length).collect()
}

#[test]
fn search_at_the_length_limit_is_accepted() {
    assert!(Search::try_from(search_of_length(MAX_SEARCH_LENGTH)).is_ok());
}

#[test]
fn search_over_the_length_limit_is_rejected() {
    assert!(Search::try_from(search_of_length(MAX_SEARCH_LENGTH + 1)).is_err());
}
