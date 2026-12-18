use super::card_by_name;
use super::tests_decklists::{DOMAIN_MAIN, DOMAIN_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 921894) on 2026-12-17.
#[test]
fn every_new_domain_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Indatha Triome", "ec2b3779-55f7-4169-aa66-6312fb52721f", "({T}: Add {W}, {B}, or {G}.)\nThis land enters tapped.\nCycling {3} ({3}, Discard this card: Draw a card.)"),
        ("Leyline Binding", "b49642f6-20bd-468d-9dac-e578f9ac3091", "Flash\nDomain \u{2014} This spell costs {1} less to cast for each basic land type among lands you control.\nWhen this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."),
        ("Leyline of the Guildpact", "6b2e6a51-b9e6-4848-b7d7-98f02f2b897f", "If this card is in your opening hand, you may begin the game with it on the battlefield.\nEach nonland permanent you control is all colors.\nLands you control are every basic land type in addition to their other types."),
        ("Lush Portico", "d51831b1-7394-456e-a1de-6787a59f5932", "({T}: Add {G} or {W}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Territorial Kavu", "5f0be4ce-898e-4849-ab8f-a85fb05c3017", "Domain \u{2014} Territorial Kavu's power and toughness are each equal to the number of basic land types among lands you control.\nWhenever this creature attacks, choose one \u{2014}\n\u{2022} Discard a card. If you do, draw a card.\n\u{2022} Exile up to one target card from a graveyard."),
        ("Scion of Draco", "fd547632-a29a-4dad-a9da-155882391815", "Domain \u{2014} This spell costs {2} less to cast for each basic land type among lands you control.\nFlying\nEach creature you control has vigilance if it's white, hexproof if it's blue, lifelink if it's black, first strike if it's red, and trample if it's green."),
        ("Stubborn Denial", "3adc3af3-5086-4d61-b38c-c1dddeaeebe6", "Counter target noncreature spell unless its controller pays {1}.\nFerocious \u{2014} If you control a creature with power 4 or greater, counter that spell instead."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

const ARENA: &str = "Arena of Glory";
const ARENA_ID: &str = "63dfe794-5f56-41ec-9883-5523b41cc3e0";
const ARENA_TEXT: &str = "This land enters tapped unless you control a Mountain.\n{T}: Add {R}.\n{R}, {T}, Exert this land: Add {R}{R}. If any of that mana is spent on a creature spell, it gains haste until end of turn. (An exerted permanent won't untap during your next untap step.)";

#[test]
fn arena_of_glory_carries_its_scryfall_oracle_text() {
    let card = card_by_name(ARENA).unwrap();
    assert_eq!(card.oracle_id, ARENA_ID);
    assert_eq!(card.rules_text, ARENA_TEXT);
}

#[test]
fn every_card_in_the_frozen_domain_list_has_an_oracle_id_and_text() {
    for (name, _) in DOMAIN_MAIN.iter().chain(DOMAIN_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
