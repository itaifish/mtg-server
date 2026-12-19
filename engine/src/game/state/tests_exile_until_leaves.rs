use super::tests_helper::{add_object, two_player_game};
use super::GameState;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const LINKS_FIELD: &str = "exiled_until_leaves";

fn enchantment() -> CardDefinition {
    CardDefinition {
        name: "Test Enchantment".into(),
        card_types: vec![CardType::Enchantment],
        ..Default::default()
    }
}

fn put(state: &mut GameState, owner: &str) -> ObjectId {
    let id = add_object(state, owner, enchantment());
    state.battlefield.insert(id);
    id
}

/// A source on the battlefield and a card it exiled.
fn linked(state: &mut GameState) -> (ObjectId, ObjectId) {
    let source = put(state, ALICE);
    let card = put(state, BOB);
    state.move_object(card, ZoneType::Exile);
    state.link_exile_until_leaves(source, card);
    (source, card)
}

// CR 610.3
#[test]
fn the_exile_lasts_while_the_source_stays_on_the_battlefield() {
    let mut state = two_player_game();
    linked(&mut state);
    assert_eq!(state.take_ended_exile(), None);
    assert_eq!(state.exiled_until_leaves.len(), 1);
}

// CR 610.3
#[test]
fn the_exile_ends_when_the_source_leaves_the_battlefield() {
    let mut state = two_player_game();
    let (source, card) = linked(&mut state);
    state.move_object(source, ZoneType::Graveyard);

    assert_eq!(state.take_ended_exile(), Some(card));
    assert!(state.exiled_until_leaves.is_empty());
    assert_eq!(state.take_ended_exile(), None);
}

// CR 400.7: the source that came back is a new object.
#[test]
fn the_exile_ends_when_the_source_left_and_came_back() {
    let mut state = two_player_game();
    let (source, card) = linked(&mut state);
    state.move_object(source, ZoneType::Exile);
    state.move_object(source, ZoneType::Battlefield);

    assert_eq!(state.take_ended_exile(), Some(card));
}

// CR 400.7: the card that left exile is a new object.
#[test]
fn a_card_that_left_exile_is_dropped_from_the_links() {
    let mut state = two_player_game();
    let (source, card) = linked(&mut state);
    state.move_object(card, ZoneType::Graveyard);
    state.move_object(source, ZoneType::Graveyard);

    assert_eq!(state.take_ended_exile(), None);
    assert!(state.exiled_until_leaves.is_empty());
}

#[test]
fn each_source_ends_the_exile_of_its_cards_only() {
    let mut state = two_player_game();
    let (first_source, first_card) = linked(&mut state);
    linked(&mut state);
    state.move_object(first_source, ZoneType::Graveyard);

    assert_eq!(state.take_ended_exile(), Some(first_card));
    assert_eq!(state.take_ended_exile(), None);
    assert_eq!(state.exiled_until_leaves.len(), 1);
}

// A game saved before the field existed loads with no links, and a state
// with no links is stored without the field.
#[test]
fn the_links_are_stored_only_when_there_are_some() {
    let mut state = two_player_game();
    let stored = serde_json::to_value(&state).unwrap();
    assert!(stored.get(LINKS_FIELD).is_none());
    let loaded: GameState = serde_json::from_value(stored).unwrap();
    assert!(loaded.exiled_until_leaves.is_empty());

    linked(&mut state);
    let stored = serde_json::to_value(&state).unwrap();
    let loaded: GameState = serde_json::from_value(stored).unwrap();
    assert_eq!(loaded.exiled_until_leaves, state.exiled_until_leaves);
}
