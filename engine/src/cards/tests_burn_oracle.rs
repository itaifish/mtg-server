use super::card_by_name;
use super::tests_decklists::{BURN_MAIN, BURN_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 924748) on 2026-12-18.
#[test]
fn every_new_burn_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Barbarian Ring", "eeb9377b-72c1-4214-9a66-0f55577c17d1", "{T}: Add {R}. This land deals 1 damage to you.\nThreshold \u{2014} {R}, {T}, Sacrifice this land: It deals 2 damage to any target. Activate only if there are seven or more cards in your graveyard."),
        ("Boltwave", "bb8cccc8-e56f-42fa-a0d7-fc889b5e1c7b", "Boltwave deals 3 damage to each opponent."),
        ("Chandra's Incinerator", "515cee6a-a2e1-4eeb-8e1d-293724313b14", "This spell costs {X} less to cast, where X is the total amount of noncombat damage dealt to your opponents this turn.\nTrample\nWhenever a source you control deals noncombat damage to an opponent, this creature deals that much damage to target creature or planeswalker that player controls."),
        ("Deflecting Palm", "dc5dffc8-fac5-4956-bac4-1ad2cc16f6be", "The next time a source of your choice would deal damage to you this turn, prevent that damage. If damage is prevented this way, Deflecting Palm deals that much damage to that source's controller."),
        ("Eidolon of the Great Revel", "2fd7018e-1c36-4d7f-8f72-22f2f7f60c60", "Whenever a player casts a spell with mana value 3 or less, this creature deals 2 damage to that player."),
        ("Goblin Guide", "51d9564b-44fc-4de1-9119-09d7b4089378", "Haste\nWhenever this creature attacks, defending player reveals the top card of their library. If it's a land card, that player puts it into their hand."),
        ("Lava Spike", "2837888c-bfa8-4955-9334-0605ad409f7e", "Lava Spike deals 3 damage to target player or planeswalker."),
        ("Lithomantic Barrage", "5e414dc2-d0ff-43e5-9aa2-cd9d96de6d89", "This spell can't be countered.\nLithomantic Barrage deals 1 damage to target creature or planeswalker. It deals 5 damage instead if that target is white and/or blue."),
        ("Magebane Lizard", "0c38f159-367b-4e4b-94cd-bf1b0721c3a8", "Whenever a player casts a noncreature spell, this creature deals damage to that player equal to the number of noncreature spells they've cast this turn."),
        ("Rift Bolt", "2b8afa9f-4236-4c02-a8d5-3c145caecfd6", "Rift Bolt deals 3 damage to any target.\nSuspend 1\u{2014}{R} (Rather than cast this card from your hand, you may pay {R} and exile it with a time counter on it. At the beginning of your upkeep, remove a time counter. When the last is removed, you may cast it without paying its mana cost.)"),
        ("Roiling Vortex", "34f83b7a-45a7-40a8-abcb-31d7aae4cea1", "At the beginning of each player's upkeep, this enchantment deals 1 damage to them.\nWhenever a player casts a spell, if no mana was spent to cast that spell, this enchantment deals 5 damage to that player.\n{R}: Your opponents can't gain life this turn."),
        ("Seal of Fire", "348a345e-4639-41ca-b015-a5d43459eb64", "Sacrifice this enchantment: It deals 2 damage to any target."),
        ("Searing Blaze", "74b08a70-b0bb-4340-98a0-b1d5b7c9d2cc", "Searing Blaze deals 1 damage to target player or planeswalker and 1 damage to target creature that player or that planeswalker's controller controls.\nLandfall \u{2014} If you had a land enter the battlefield under your control this turn, Searing Blaze deals 3 damage to that player or planeswalker and 3 damage to that creature instead."),
        ("Skewer the Critics", "c43b616e-ef87-4c12-810b-a1a3260168fa", "Spectacle {R} (You may cast this spell for its spectacle cost rather than its mana cost if an opponent lost life this turn.)\nSkewer the Critics deals 3 damage to any target."),
        ("Smash to Smithereens", "e0583f29-c344-4b56-b0dc-bef1089a95c7", "Destroy target artifact. Smash to Smithereens deals 3 damage to that artifact's controller."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_burn_list_has_an_oracle_id_and_text() {
    for (name, _) in BURN_MAIN.iter().chain(BURN_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
