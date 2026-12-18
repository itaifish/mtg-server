use super::card_by_name;
use super::tests_decklists::{VALAKUT_MAIN, VALAKUT_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 923551) on 2026-12-17.
#[test]
fn every_new_valakut_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Collector Ouphe", "0c4bc9ea-a5fd-4f44-96a1-5448eee228c4", "Activated abilities of artifacts can't be activated."),
        ("Dryad of the Ilysian Grove", "bdbde5d0-f5e4-44da-b27c-b4ad6f374cc9", "You may play an additional land on each of your turns.\nLands you control are every basic land type in addition to their other types."),
        ("Farseek", "495e52e6-4c2b-4574-9474-eadbdcc8b4ac", "Search your library for a Plains, Island, Swamp, or Mountain card, put it onto the battlefield tapped, then shuffle."),
        ("Guerrilla Gorilla", "6cb65b68-91b2-45ba-867b-3b31d6dd5643", "Reach\nSacrifice this creature: Destroy target noncreature artifact or noncreature enchantment. Activate only as a sorcery."),
        ("Hexhaven Invigorator", "12d617b1-c95b-4b1c-a586-ccfdf5898b03", "Vigilance\nWhenever this creature is dealt damage, you may search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle."),
        ("Icetill Explorer", "109cdefd-e8cc-4ac7-b6ba-2cfdef8d780f", "You may play an additional land on each of your turns.\nYou may play lands from your graveyard.\nLandfall \u{2014} Whenever a land you control enters, mill a card."),
        ("Mine Collapse", "83df0f44-86ca-4adb-9f3a-da1ba6dd7a6d", "If it's your turn, you may sacrifice a Mountain rather than pay this spell's mana cost.\nMine Collapse deals 5 damage to target creature or planeswalker."),
        ("Sakura-Tribe Elder", "e3afc704-220f-498f-9eaa-0821b17dc24c", "Sacrifice this creature: Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle."),
        ("Sheltered Thicket", "db8d8643-3d0b-4f20-bf53-f4cd26a0e8df", "({T}: Add {R} or {G}.)\nThis land enters tapped.\nCycling {2} ({2}, Discard this card: Draw a card.)"),
        ("Soulless Jailer", "7866ab01-22f3-4d87-bdb0-c0ae0e91ffc9", "Permanent cards in graveyards can't enter the battlefield.\nPlayers can't cast noncreature spells from graveyards or exile."),
        ("Valakut, the Molten Pinnacle", "1bc44216-4e06-4f66-89b7-5c327004604e", "This land enters tapped.\nWhenever a Mountain you control enters, if you control at least five other Mountains, you may have this land deal 3 damage to any target.\n{T}: Add {R}."),
        ("Wrenn and Six", "108ae90a-50fa-4cfd-b751-d630e41425fe", "+1: Return up to one target land card from your graveyard to your hand.\n\u{2212}1: Wrenn and Six deals 1 damage to any target.\n\u{2212}7: You get an emblem with \"Instant and sorcery cards in your graveyard have retrace.\" (You may cast instant and sorcery cards from your graveyard by discarding a land card in addition to paying their other costs.)"),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_valakut_list_has_an_oracle_id_and_text() {
    for (name, _) in VALAKUT_MAIN.iter().chain(VALAKUT_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
