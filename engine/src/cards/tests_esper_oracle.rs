use super::card_by_name;
use super::tests_decklists::{ESPER_MAIN, ESPER_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 922340) on 2026-12-17.
#[test]
fn every_new_esper_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Ketramose, the New Dawn", "de41ad94-b9d7-4c2b-bfa6-394d18737228", "Menace, lifelink, indestructible\nKetramose can't attack or block unless there are seven or more cards in exile.\nWhenever one or more cards are put into exile from graveyards and/or the battlefield during your turn, you draw a card and lose 1 life."),
        ("No More Lies", "ead1ee6a-e0da-46d5-89e8-31e8c0270bc2", "Counter target spell unless its controller pays {3}. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."),
        ("Strix Serenade", "7ca3aa03-e62d-464a-9111-e754abe17f76", "Counter target artifact, creature, or planeswalker spell. Its controller creates a 2/2 blue Bird creature token with flying."),
        ("River of Tears", "8a83d284-75a0-4901-b7d9-c4b7586ee327", "{T}: Add {U}. If you played a land this turn, add {B} instead."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_esper_list_has_an_oracle_id_and_text() {
    for (name, _) in ESPER_MAIN.iter().chain(ESPER_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
