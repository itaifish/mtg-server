use super::card_by_name;
use super::tests_decklists::{DIMIR_MAIN, DIMIR_SIDEBOARD};

/// The Scryfall oracle text of every card the deck adds, fetched for the
/// frozen list (mtgtop8 deck 924234) on 2026-12-16.
#[test]
fn every_new_card_carries_its_scryfall_oracle_text() {
    let expected = [
        (
            "Cling to Dust",
            "Exile target card from a graveyard. If it was a creature card, you gain 3 life. Otherwise, you draw a card.\nEscape—{3}{B}, Exile five other cards from your graveyard. (You may cast this card from your graveyard for its escape cost.)",
        ),
        ("Counterspell", "Counter target spell."),
        (
            "Drown in the Loch",
            "Choose one —\n• Counter target spell with mana value less than or equal to the number of cards in its controller's graveyard.\n• Destroy target creature with mana value less than or equal to the number of cards in its controller's graveyard.",
        ),
        (
            "Force of Negation",
            "If it's not your turn, you may exile a blue card from your hand rather than pay this spell's mana cost.\nCounter target noncreature spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard.",
        ),
        (
            "Harbinger of the Seas",
            "Nonbasic lands are Islands.",
        ),
        (
            "Misty Rainforest",
            "{T}, Pay 1 life, Sacrifice this land: Search your library for a Forest or Island card, put it onto the battlefield, then shuffle.",
        ),
        (
            "Murktide Regent",
            "Delve (Each card you exile from your graveyard while casting this spell pays for {1}.)\nFlying\nThis creature enters with a +1/+1 counter on it for each instant and sorcery card exiled with it.\nWhenever an instant or sorcery card leaves your graveyard, put a +1/+1 counter on this creature.",
        ),
        (
            "Orcish Bowmasters",
            "Flash\nWhen this creature enters and whenever an opponent draws a card except the first one they draw in each of their draw steps, this creature deals 1 damage to any target. Then amass Orcs 1.",
        ),
        (
            "Psychic Frog",
            "Whenever this creature deals combat damage to a player or planeswalker, draw a card.\nDiscard a card: Put a +1/+1 counter on this creature.\nExile three cards from your graveyard: This creature gains flying until end of turn.",
        ),
        (
            "Spell Snare",
            "Counter target spell with mana value 2.",
        ),
        (
            "Subtlety",
            "Flash\nFlying\nWhen this creature enters, choose up to one target creature spell or planeswalker spell. Its owner puts it on their choice of the top or bottom of their library.\nEvoke—Exile a blue card from your hand.",
        ),
        (
            "Tamiyo, Inquisitive Student",
            "Flying\nWhenever Tamiyo attacks, investigate. (Create a Clue token. It's an artifact with \"{2}, Sacrifice this token: Draw a card.\")\nWhen you draw your third card in a turn, exile Tamiyo, then return her to the battlefield transformed under her owner's control.",
        ),
        (
            "Theorist's Sanctum",
            "({T}: Add {U}.)\nAs this land enters, you may behold a Jace. If you don't, this land enters tapped. (To behold a Jace, choose a Jace you control or reveal a Jace card from your hand.)\n{2}{U}, {T}: Empower Jace 2.",
        ),
        (
            "Toxic Deluge",
            "As an additional cost to cast this spell, pay X life.\nAll creatures get -X/-X until end of turn.",
        ),
    ];
    for (name, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_list_is_registered() {
    for (name, _) in DIMIR_MAIN.iter().chain(DIMIR_SIDEBOARD.iter()) {
        assert!(card_by_name(name).is_some(), "{name} is not registered");
    }
}
