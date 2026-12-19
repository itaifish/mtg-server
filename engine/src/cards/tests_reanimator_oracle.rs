use super::card_by_name;
use super::tests_decklists::{REANIMATOR_MAIN, REANIMATOR_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 924447) on 2026-12-16.
#[test]
fn every_new_reanimator_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Faithful Mending", "b997a982-09e1-4ae1-a972-3c2e5f101e8c", "You gain 2 life, draw two cards, then discard two cards.\nFlashback {1}{W}{U} (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Fallaji Archaeologist", "bf037457-82e3-45fd-bc17-5bc25e66c15e", "When this creature enters, mill three cards. You may put a noncreature, nonland card from among the cards milled this way into your hand. If you don't, put a +1/+1 counter on this creature. (To mill a card, put the top card of your library into your graveyard.)"),
        ("Griselbrand", "f759d112-76db-4091-a22b-b9f19ab6fa5f", "Flying, lifelink\nPay 7 life: Draw seven cards."),
        ("Goryo's Vengeance", "3ea3c681-f0ad-45a2-bc25-2813efd8d560", "Return target legendary creature card from your graveyard to the battlefield. That creature gains haste. Exile it at the beginning of the next end step.\nSplice onto Arcane {2}{B} (As you cast an Arcane spell, you may reveal this card from your hand and pay its splice cost. If you do, add this card's effects to that spell.)"),
        ("Overgrown Tomb", "975ec9a3-6f20-4177-8211-82526e092538", "({T}: Add {B} or {G}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("March of Otherworldly Light", "ed06e421-480c-40c8-8c3e-1e466e5327b2", "As an additional cost to cast this spell, you may exile any number of white cards from your hand. This spell costs {2} less to cast for each card exiled this way.\nExile target artifact, creature, or enchantment with mana value X or less."),
        ("Atraxa, Grand Unifier", "abbcb153-0763-44c6-964f-b4ff0eb64257", "Flying, vigilance, deathtouch, lifelink\nWhen Atraxa enters, reveal the top ten cards of your library. For each card type, you may put a card of that type from among the revealed cards into your hand. Put the rest on the bottom of your library in a random order. (Artifact, battle, creature, enchantment, instant, land, planeswalker, and sorcery are card types.)"),
        ("Otherworldly Gaze", "be668c2d-71ea-4346-8980-1fbf5e4cbed3", "Surveil 3. (Look at the top three cards of your library, then put any number of them into your graveyard and the rest on top of your library in any order.)\nFlashback {1}{U} (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Superior Spider-Man", "636cc915-9d1b-4ffe-9e74-795b78663911", "Mind Swap \u{2014} You may have Superior Spider-Man enter as a copy of any creature card in a graveyard, except his name is Superior Spider-Man and he's a 4/4 Spider Human Hero in addition to his other types. When you do, exile that card."),
        ("The Theorist, Jace Beleren", "89a6e876-0b00-4671-9652-766fd7ef9bf2", "At the beginning of each opponent's draw step, you draw a card.\n+1: Create a 1/1 blue Illusion creature token.\n\u{2212}2: For each opponent, return up to one target artifact or creature that player controls to its owner's hand.\n\u{2212}6: Draw three cards. Then put X +1/+1 counters on each creature you control, where X is the number of cards in your hand."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_reanimator_list_has_an_oracle_id_and_text() {
    for (name, _) in REANIMATOR_MAIN.iter().chain(REANIMATOR_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
