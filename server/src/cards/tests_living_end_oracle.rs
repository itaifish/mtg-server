use super::card_by_name;
use super::tests_decklists::{LIVING_END_MAIN, LIVING_END_SIDEBOARD};

/// The Scryfall oracle text of every card the deck adds, fetched for the
/// frozen list (mtgtop8 deck 924330) on 2026-12-16.
#[test]
fn every_new_living_end_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Colossal Skyturtle", "Flying, ward {2}\nChannel \u{2014} {2}{G}, Discard this card: Return target card from your graveyard to your hand.\nChannel \u{2014} {1}{U}, Discard this card: Return target creature to its owner's hand."),
        ("Temple Garden", "({T}: Add {G} or {W}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Endurance", "Flash\nReach\nWhen this creature enters, up to one target player puts all the cards from their graveyard on the bottom of their library in a random order.\nEvoke\u{2014}Exile a green card from your hand."),
        ("Stomping Ground", "({T}: Add {R} or {G}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Generous Ent", "Reach\nWhen this creature enters, create a Food token. (It's an artifact with \"{2}, {T}, Sacrifice this token: You gain 3 life.\")\nForestcycling {1} ({1}, Discard this card: Search your library for a Forest card, reveal it, put it into your hand, then shuffle.)"),
        ("Hedge Maze", "({T}: Add {G} or {U}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Shardless Agent", "Cascade (When you cast this spell, exile cards from the top of your library until you exile a nonland card that costs less. You may cast it without paying its mana cost. Put the exiled cards on the bottom in a random order.)"),
        ("Oliphaunt", "Trample\nWhenever this creature attacks, another target creature you control gets +2/+0 and gains trample until end of turn.\nMountaincycling {1} ({1}, Discard this card: Search your library for a Mountain card, reveal it, put it into your hand, then shuffle.)"),
        ("Seasoned Cryomancer", "When this creature enters, draw two cards, then discard two cards. When you discard one or more nonland cards this way, tap up to that many target creatures and put a stun counter on each of them.\n{3}{U}{U}, Exile this card from your graveyard: Draw two cards."),
        ("Living End", "Suspend 3\u{2014}{2}{B}{B}\nEach player exiles all creature cards from their graveyard, then sacrifices all creatures they control, then puts all cards they exiled this way onto the battlefield."),
        ("Striped Riverwinder", "Hexproof (This creature can't be the target of spells or abilities your opponents control.)\nCycling {U} ({U}, Discard this card: Draw a card.)"),
        ("Commercial District", "({T}: Add {R} or {G}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Breeding Pool", "({T}: Add {G} or {U}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Violent Outburst", "Cascade (When you cast this spell, exile cards from the top of your library until you exile a nonland card that costs less. You may cast it without paying its mana cost. Put the exiled cards on the bottom in a random order.)\nCreatures you control get +1/+0 until end of turn."),
        ("Waker of Waves", "Creatures your opponents control get -1/-0.\n{1}{U}, Discard this card: Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard."),
        ("Wistfulness", "When this creature enters, if {G}{G} was spent to cast it, exile target artifact or enchantment an opponent controls.\nWhen this creature enters, if {U}{U} was spent to cast it, draw two cards, then discard a card.\nEvoke {G/U}{G/U} (You may cast this spell for its evoke cost. If you do, it's sacrificed when it enters.)"),
        ("Clarion Conqueror", "Flying\nActivated abilities of artifacts, creatures, and planeswalkers can't be activated."),
        ("Inevitable Betrayal", "Suspend 3\u{2014}{1}{U}{U} (Rather than cast this card from your hand, pay {1}{U}{U} and exile it with three time counters on it. At the beginning of your upkeep, remove a time counter. When the last is removed, you may cast it without paying its mana cost.)\nSearch target opponent's library for a creature card and put that card onto the battlefield under your control. Then that player shuffles."),
    ];
    for (name, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.rules_text, text, "{name}");
    }
}

/// Every card of the list, the cards earlier decks added included, carries
/// its Scryfall oracle text.
#[test]
fn every_card_in_the_frozen_living_end_list_carries_its_oracle_text() {
    for (name, _) in LIVING_END_MAIN.iter().chain(LIVING_END_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
    }
}
