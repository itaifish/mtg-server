use super::LibraryFilter;
use crate::game::card::{CardDefinition, CardType, Supertype};

fn land(supertypes: Vec<Supertype>) -> CardDefinition {
    CardDefinition {
        card_types: vec![CardType::Land],
        supertypes,
        ..Default::default()
    }
}

fn basic_land_filter() -> LibraryFilter {
    LibraryFilter {
        card_types: vec![CardType::Land],
        basic: true,
        ..Default::default()
    }
}

#[test]
fn a_basic_land_filter_matches_a_basic_land() {
    assert!(basic_land_filter().matches(&land(vec![Supertype::Basic])));
}

#[test]
fn a_basic_land_filter_does_not_match_a_nonbasic_or_legendary_land() {
    assert!(!basic_land_filter().matches(&land(vec![])));
    assert!(!basic_land_filter().matches(&land(vec![Supertype::Legendary])));
}

// The stored shape of filters saved before the field existed is unchanged.
#[test]
fn a_filter_that_does_not_ask_for_basic_serializes_without_the_field() {
    let json = serde_json::to_value(LibraryFilter::default()).unwrap();

    assert!(json.get("basic").is_none());
}
