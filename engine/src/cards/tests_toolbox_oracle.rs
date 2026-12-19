use super::card_by_name;
use super::tests_decklists::{TOOLBOX_MAIN, TOOLBOX_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 923567) on 2026-12-17.
#[test]
fn every_new_toolbox_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Carrion Feeder", "a1cc5e37-b09a-4b7f-afd5-77c1c35aa425", "This creature can't block.\nSacrifice a creature: Put a +1/+1 counter on this creature."),
        ("Cauldron Familiar", "a7dc2e62-1c50-4ed7-b71f-2d782a447a5e", "When this creature enters, each opponent loses 1 life and you gain 1 life.\nSacrifice a Food: Return this card from your graveyard to the battlefield."),
        ("Delighted Halfling", "f9d3b046-0b95-4103-a630-4b3fb88bb60b", "{T}: Add {C}.\n{T}: Add one mana of any color. Spend this mana only to cast a legendary spell, and that spell can't be countered."),
        ("Gilded Goose", "f2f09757-1931-47c0-a5f0-39280445489d", "Flying\nWhen this creature enters, create a Food token. (It's an artifact with \"{2}, {T}, Sacrifice this token: You gain 3 life.\")\n{1}{G}, {T}: Create a Food token.\n{T}, Sacrifice a Food: Add one mana of any color."),
        ("Haywire Mite", "749d2994-44e7-40d3-8630-7bebed239e9e", "When this creature dies, you gain 2 life.\n{G}, Sacrifice this creature: Exile target noncreature artifact or noncreature enchantment."),
        ("Samwise Gamgee", "7ce37c26-91ea-493f-bfc3-a890d4538bc1", "Whenever another nontoken creature you control enters, create a Food token. (It's an artifact with \"{2}, {T}, Sacrifice this token: You gain 3 life.\")\nSacrifice three Foods: Return target historic card from your graveyard to your hand. (Artifacts, legendaries, and Sagas are historic.)"),
        ("Yawgmoth, Thran Physician", "a1e232c0-dc38-47be-a5a0-f68bc1d86a29", "Protection from Humans\nPay 1 life, Sacrifice another creature: Put a -1/-1 counter on up to one target creature and draw a card.\n{B}{B}, Discard a card: Proliferate. (Choose any number of permanents and/or players, then give each another counter of each kind already there.)"),
        ("Young Wolf", "8b492764-10b6-4506-be11-22daa9220a91", "Undying (When this creature dies, if it had no +1/+1 counters on it, return it to the battlefield under its owner's control with a +1/+1 counter on it.)"),
        ("Chord of Calling", "6789a170-f2c5-4fc0-8a45-2b2361e67410", "Convoke (Your creatures can help cast this spell. Each creature you tap while casting this spell pays for {1} or one mana of that creature's color.)\nSearch your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle."),
        ("Birthing Ritual", "37a5ab64-12e4-4aad-9a09-46a26fe9953b", "At the beginning of your end step, if you control a creature, look at the top seven cards of your library. Then you may sacrifice a creature. If you do, you may put a creature card with mana value X or less from among those cards onto the battlefield, where X is 1 plus the sacrificed creature's mana value. Put the rest on the bottom of your library in a random order."),
        ("City of Brass", "f25351e3-539b-4bbc-b92d-6480acf4d722", "Whenever this land becomes tapped, it deals 1 damage to you.\n{T}: Add one mana of any color."),
        ("Verdant Catacombs", "67d60b24-d429-4ded-90d9-06e49f28c396", "{T}, Pay 1 life, Sacrifice this land: Search your library for a Swamp or Forest card, put it onto the battlefield, then shuffle."),
        ("Abrupt Decay", "1c747fe2-289e-492a-a846-aa77707e2dc3", "This spell can't be countered.\nDestroy target nonland permanent with mana value 3 or less."),
        ("Boromir, Warden of the Tower", "d72b57e5-1c6e-4f02-968f-7e2dd24f0d3c", "Vigilance\nWhenever an opponent casts a spell, if no mana was spent to cast it, counter that spell.\nSacrifice Boromir: Creatures you control gain indestructible until end of turn. The Ring tempts you."),
        ("Dewdrop Cure", "07634620-a83a-4ca0-8a60-2a21368a2661", "Gift a card (You may promise an opponent a gift as you cast this spell. If you do, they draw a card before its other effects.)\nReturn up to two target creature cards each with mana value 2 or less from your graveyard to the battlefield. If the gift was promised, instead return up to three target creature cards each with mana value 2 or less from your graveyard to the battlefield."),
        ("Gaddock Teeg", "98dd6d43-cc56-4656-9e0c-240d0679b404", "Noncreature spells with mana value 4 or greater can't be cast.\nNoncreature spells with {X} in their mana costs can't be cast."),
        ("Grist, the Hunger Tide", "0efb0d7e-dea0-4817-a243-15066e9ef333", "As long as Grist isn't on the battlefield, it's a 1/1 Insect creature in addition to its other types.\n+1: Create a 1/1 black and green Insect creature token, then mill a card. If an Insect card was milled this way, put a loyalty counter on Grist and repeat this process.\n\u{2212}2: You may sacrifice a creature. When you do, destroy target creature or planeswalker.\n\u{2212}5: Each opponent loses life equal to the number of creature cards in your graveyard."),
        ("Skyclave Apparition", "d90af00a-d322-4265-9954-7b1e80702e18", "When this creature enters, exile up to one target nonland, nontoken permanent you don't control with mana value 4 or less.\nWhen this creature leaves the battlefield, the exiled card's owner creates an X/X blue Illusion creature token, where X is the mana value of the exiled card."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_toolbox_list_has_an_oracle_id_and_text() {
    for (name, _) in TOOLBOX_MAIN.iter().chain(TOOLBOX_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
