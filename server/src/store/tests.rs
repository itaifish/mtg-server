use mtg_engine::game::state::GameStatus;

use super::{status_from_name, status_name, ALL_STATUSES};

#[test]
fn every_status_round_trips_through_its_stored_name() {
    for status in ALL_STATUSES {
        assert_eq!(status_from_name(status_name(status)), Some(status));
    }
}

#[test]
fn stored_names_match_the_rows_written_before_the_lookup_existed() {
    // Earlier versions stored the Debug text of the status.
    for status in ALL_STATUSES {
        assert_eq!(status_name(status), format!("{status:?}"));
    }
}

#[test]
fn unknown_name_maps_to_no_status() {
    assert_eq!(status_from_name("Paused"), None);
    assert_eq!(status_from_name(""), None);
}

#[test]
fn finished_name_is_the_one_the_list_query_filters_on() {
    assert_eq!(status_name(GameStatus::Finished), "Finished");
}
