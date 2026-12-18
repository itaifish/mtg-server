use super::card_by_name;
use super::tests_decklists::{BELCHER_MAIN, BELCHER_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 923687) on 2026-12-17.
#[test]
fn every_new_belcher_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Disrupting Shoal", "2912d93d-ed51-41ef-b64f-3cb6581c09e5", "You may exile a blue card with mana value X from your hand rather than pay this spell's mana cost.\nCounter target spell if its mana value is X."),
        ("Flare of Denial", "437cfd16-94bc-43ba-afd8-e9e9d028a4ca", "You may sacrifice a nontoken blue creature rather than pay this spell's mana cost.\nCounter target spell."),
        ("Flusterstorm", "86bf58f2-7f25-4e10-b797-25e0e8e67769", "Counter target instant or sorcery spell unless its controller pays {1}.\nStorm (When you cast this spell, copy it for each spell cast before it this turn. You may choose new targets for the copies.)"),
        ("Goblin Charbelcher", "c9b1557b-70b1-44f2-9fc2-7aa0b035b187", "{3}, {T}: Reveal cards from the top of your library until you reveal a land card. This artifact deals damage equal to the number of nonland cards revealed this way to any target. If the revealed land card was a Mountain, this artifact deals double that damage instead. Put the revealed cards on the bottom of your library in any order."),
        ("Hydroelectric Specimen", "573151f0-00d4-4a8a-8a09-745c5f376532", "Flash\nWhen this creature enters, you may change the target of target instant or sorcery spell with a single target to this creature."),
        ("Jwari Disruption", "941a4b14-ea2a-4bd0-8cc2-d609f80df32c", "Counter target spell unless its controller pays {1}."),
        ("Lotus Bloom", "04cf02dc-f053-414e-87d8-1537f25bcbf4", "Suspend 3\u{2014}{0} (Rather than cast this card from your hand, pay {0} and exile it with three time counters on it. At the beginning of your upkeep, remove a time counter. When the last is removed, you may cast it without paying its mana cost.)\n{T}, Sacrifice this artifact: Add three mana of any one color."),
        ("Sea Gate Restoration", "4a8d41fe-e04d-484b-a7d1-19be311e6ca7", "Draw cards equal to the number of cards in your hand plus one. You have no maximum hand size for the rest of the game."),
        ("Suppression Ray", "b592568b-11b0-4081-90a7-30cfb9c1ba80", "Tap all creatures target player controls. You may pay any amount of {E}. If you do, choose up to that many creatures tapped this way. Put a stun counter on each of them. (If a permanent with a stun counter would become untapped, remove one from it instead.)"),
        ("Tameshi, Reality Architect", "b47b3cfe-7005-4b33-9d41-83b60808e12b", "Whenever one or more noncreature permanents are returned to hand, draw a card. This ability triggers only once each turn.\n{X}{W}, Return a land you control to its owner's hand: Return target artifact or enchantment card with mana value X or less from your graveyard to the battlefield. Activate only as a sorcery."),
        ("Thundertrap Trainer", "d0be5969-0442-4557-a5fc-bee56e1835c2", "Offspring {4} (You may pay an additional {4} as you cast this spell. If you do, when this creature enters, create a 1/1 token copy of it.)\nWhen this creature enters, look at the top four cards of your library. You may reveal a noncreature, nonland card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."),
        ("Waterlogged Teachings", "e6ad1be9-f13d-4590-b3db-e2d0fff46f03", "Search your library for an instant card or a card with flash, reveal it, put it into your hand, then shuffle."),
        ("Whir of Invention", "152b91c9-cc07-4ca8-944f-9bc2242a2283", "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)\nSearch your library for an artifact card with mana value X or less, put it onto the battlefield, then shuffle."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

/// CR 712.1: each modal double-faced card the deck adds has a land face
/// with the oracle id of the card.
#[test]
fn every_new_belcher_modal_card_has_its_land_face() {
    let expected = [
        ("Hydroelectric Specimen", "Hydroelectric Laboratory", "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {U}."),
        ("Jwari Disruption", "Jwari Ruins", "This land enters tapped.\n{T}: Add {U}."),
        ("Sea Gate Restoration", "Sea Gate, Reborn", "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {U}."),
        ("Suppression Ray", "Orderly Plaza", "This land enters tapped.\n{T}: Add {W} or {U}."),
        ("Waterlogged Teachings", "Inundated Archive", "This land enters tapped.\n{T}: Add {U} or {B}."),
    ];
    for (name, land, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        let back = card
            .back_face
            .as_deref()
            .unwrap_or_else(|| panic!("{name}"));
        assert!(card.modal, "{name}");
        assert_eq!(back.name, land, "{name}");
        assert_eq!(back.rules_text, text, "{name}");
        assert_eq!(back.oracle_id, card.oracle_id, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_belcher_list_has_an_oracle_id_and_text() {
    for (name, _) in BELCHER_MAIN.iter().chain(BELCHER_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
