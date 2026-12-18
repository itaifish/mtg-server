use super::card_by_name;
use super::tests_decklists::{STORM_MAIN, STORM_SIDEBOARD};

/// The Scryfall oracle text of every card the deck adds, fetched for the
/// frozen list (mtgtop8 deck 924454) on 2026-12-16.
#[test]
fn every_new_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Artist's Talent", "(Gain the next level as a sorcery to add its ability.)\nWhenever you cast a noncreature spell, you may discard a card. If you do, draw a card.\n{2}{R}: Level 2\nNoncreature spells you cast cost {1} less to cast.\n{2}{R}: Level 3\nIf a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead."),
        ("Ruby Medallion", "Red spells you cast cost {1} less to cast."),
        ("Hex Magic", "Exile all the cards from your hand, then draw that many cards. Until the end of your next turn, you may play cards exiled this way."),
        ("Past in Flames", "Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.\nFlashback {4}{R} (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Pyretic Ritual", "Add {R}{R}{R}."),
        ("Manamorphose", "Add two mana in any combination of colors.\nDraw a card."),
        ("Reckless Impulse", "Exile the top two cards of your library. Until the end of your next turn, you may play those cards."),
        ("Desperate Ritual", "Add {R}{R}{R}.\nSplice onto Arcane {1}{R} (As you cast an Arcane spell, you may reveal this card from your hand and pay its splice cost. If you do, add this card's effects to that spell.)"),
        ("Twinned Vision", "Draw a card. If this spell wasn't cast from your hand, draw two cards instead.\nFlashback—{1}{U/R}{U/R}, Discard a card. (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Wish", "You may play a card you own from outside the game this turn."),
        ("Wrenn's Resolve", "Exile the top two cards of your library. Until the end of your next turn, you may play those cards."),
        ("Grapeshot", "Grapeshot deals 1 damage to any target.\nStorm (When you cast this spell, copy it for each spell cast before it this turn. You may choose new targets for the copies.)"),
        ("Empty the Warrens", "Create two 1/1 red Goblin creature tokens.\nStorm (When you cast this spell, copy it for each spell cast before it this turn.)"),
        ("Ral, Monsoon Mage", "Instant and sorcery spells you cast cost {1} less to cast.\nWhenever you cast an instant or sorcery spell during your turn, flip a coin. If you lose the flip, Ral deals 1 damage to you. If you win the flip, you may exile Ral. If you do, return him to the battlefield transformed under his owner's control."),
        ("Brotherhood's End", "Choose one —\n• Brotherhood's End deals 3 damage to each creature and each planeswalker.\n• Destroy all artifacts with mana value 3 or less."),
    ];
    for (name, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.rules_text, text, "{name}");
    }
}

/// The back face of Ral, Monsoon Mage, from the same Scryfall fetch.
#[test]
fn ral_leyline_prodigy_carries_its_scryfall_oracle_text() {
    let ral = card_by_name("Ral, Monsoon Mage").expect("Ral is registered");
    let back = ral.back_face.as_ref().expect("Ral has a back face");
    assert_eq!(back.name, "Ral, Leyline Prodigy");
    assert_eq!(back.rules_text, "Ral enters with an additional loyalty counter on him for each instant and sorcery spell you've cast this turn.\n+1: Until your next turn, instant and sorcery spells you cast cost {1} less to cast.\n\u{2212}2: Ral deals 2 damage divided as you choose among one or two targets. Draw a card if you control a blue permanent other than Ral.\n\u{2212}8: Exile the top eight cards of your library. You may cast instant and sorcery spells from among them this turn without paying their mana costs.");
}

#[test]
fn every_card_in_the_frozen_list_is_registered() {
    for (name, _) in STORM_MAIN.iter().chain(STORM_SIDEBOARD.iter()) {
        assert!(card_by_name(name).is_some(), "{name} is not registered");
    }
}
