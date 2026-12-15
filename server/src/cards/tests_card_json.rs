use super::registry::all_cards;
use crate::game::card::CardDefinition;

/// Game state is stored as JSON, and it holds the definition of every card in
/// the game.
#[test]
fn every_registered_card_round_trips_through_json() {
    for card in all_cards() {
        let stored = serde_json::to_value(&card)
            .unwrap_or_else(|error| panic!("{} is not stored as JSON: {error}", card.name));
        let restored: CardDefinition = serde_json::from_value(stored)
            .unwrap_or_else(|error| panic!("{} is not read back: {error}", card.name));
        assert_eq!(restored.name, card.name);
    }
}
