use super::card_by_name;
use super::tests_decklists::{GRIXIS_MAIN, GRIXIS_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 924938) on 2026-12-18.
#[test]
fn every_new_grixis_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Archon of Cruelty", "aa1a6646-c1e6-4bff-9092-43ee3e137914", "Flying\nWhenever this creature enters or attacks, target opponent sacrifices a creature or planeswalker of their choice, discards a card, and loses 3 life. You draw a card and gain 3 life."),
        ("Faithless Looting", "3d6fa57a-aa53-4b5c-b8af-a7612c823117", "Draw two cards, then discard two cards.\nFlashback {2}{R} (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Persist", "367d4cf2-270f-4236-af10-7d5e8ea8c9fe", "Return target nonlegendary creature card from your graveyard to the battlefield with a -1/-1 counter on it."),
        ("Pyroclasm", "e4bcd4ea-e7cd-4471-8f3b-18bb51d3d70c", "Pyroclasm deals 2 damage to each creature."),
        ("Snow-Covered Island", "5b2460a5-6ae5-4cad-ba94-1a9e98e6e4c0", "({T}: Add {U}.)"),
        ("Snow-Covered Swamp", "d8239a86-7184-4005-ba1e-2dddcd756c47", "({T}: Add {B}.)"),
        ("Thought Scour", "83101ba8-a569-4827-8c53-9ca0dfcd59a7", "Target player mills two cards.\nDraw a card."),
        ("Unearth", "4e0b647a-6e1a-421b-bca9-8d5e346bda80", "Return target creature card with mana value 3 or less from your graveyard to the battlefield.\nCycling {2} ({2}, Discard this card: Draw a card.)"),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_grixis_list_has_an_oracle_id_and_text() {
    for (name, _) in GRIXIS_MAIN.iter().chain(GRIXIS_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
