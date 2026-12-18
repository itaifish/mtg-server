use super::card_by_name;
use super::tests_decklists::{GORYOS_MAIN, GORYOS_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card in the frozen list
/// (mtggoldfish deck 8062128), fetched on 2026-12-18. The deck adds no new
/// card, so this pins the text of the cards it borrows from other decks.
const ORACLE: [(&str, &str, &str); 33] = [
        ("Atraxa, Grand Unifier", "abbcb153-0763-44c6-964f-b4ff0eb64257", "Flying, vigilance, deathtouch, lifelink\nWhen Atraxa enters, reveal the top ten cards of your library. For each card type, you may put a card of that type from among the revealed cards into your hand. Put the rest on the bottom of your library in a random order. (Artifact, battle, creature, enchantment, instant, land, planeswalker, and sorcery are card types.)"),
        ("Breeding Pool", "20283c4a-f1f0-42f0-bc08-6da87474426b", "({T}: Add {G} or {U}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Celestial Purge", "ec1f6188-2516-46ac-8a03-7b7285b23a62", "Exile target black or red permanent."),
        ("Consign to Memory", "16c39265-72d9-4c86-a961-8dd38ff9adcd", "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell."),
        ("Ephemerate", "0fd57894-b917-41c8-a394-360d1d31b236", "Exile target creature you control, then return it to the battlefield under its owner's control.\nRebound (If you cast this spell from your hand, exile it as it resolves. At the beginning of your next upkeep, you may cast this card from exile without paying its mana cost.)"),
        ("Faithful Mending", "b997a982-09e1-4ae1-a972-3c2e5f101e8c", "You gain 2 life, draw two cards, then discard two cards.\nFlashback {1}{W}{U} (You may cast this card from your graveyard for its flashback cost. Then exile it.)"),
        ("Flooded Strand", "f3c7af78-a77d-4134-82a2-a5ce84285a84", "{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Island card, put it onto the battlefield, then shuffle."),
        ("Force of Negation", "ac2173f9-f223-440a-9231-fd98762bdc6f", "If it's not your turn, you may exile a blue card from your hand rather than pay this spell's mana cost.\nCounter target noncreature spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."),
        ("Godless Shrine", "73864fcc-1bde-4bc0-831e-2b93e546e417", "({T}: Add {W} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Goryo's Vengeance", "3ea3c681-f0ad-45a2-bc25-2813efd8d560", "Return target legendary creature card from your graveyard to the battlefield. That creature gains haste. Exile it at the beginning of the next end step.\nSplice onto Arcane {2}{B} (As you cast an Arcane spell, you may reveal this card from your hand and pay its splice cost. If you do, add this card's effects to that spell.)"),
        ("Griselbrand", "f759d112-76db-4091-a22b-b9f19ab6fa5f", "Flying, lifelink\nPay 7 life: Draw seven cards."),
        ("Hallowed Fountain", "f1750962-a87c-49f6-b731-02ae971ac6ea", "({T}: Add {W} or {U}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("High Noon", "3c8cbf0f-0288-4b5e-bd4f-0f208670b6b5", "Each player can't cast more than one spell each turn.\n{4}{R}, Sacrifice this enchantment: It deals 5 damage to any target."),
        ("Island", "b2c6aa39-2d2a-459c-a555-fb48ba993373", "({T}: Add {U}.)"),
        ("March of Otherworldly Light", "ed06e421-480c-40c8-8c3e-1e466e5327b2", "As an additional cost to cast this spell, you may exile any number of white cards from your hand. This spell costs {2} less to cast for each card exiled this way.\nExile target artifact, creature, or enchantment with mana value X or less."),
        ("Marsh Flats", "dab520d0-20b4-4273-ba6b-eb07f85ea433", "{T}, Pay 1 life, Sacrifice this land: Search your library for a Plains or Swamp card, put it onto the battlefield, then shuffle."),
        ("Meticulous Archive", "ccfb8b4d-651c-418a-aa19-cb23105b3f2f", "({T}: Add {W} or {U}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Mystical Dispute", "48390b8d-db41-48a5-9bac-316660ab7252", "This spell costs {2} less to cast if it targets a blue spell.\nCounter target spell unless its controller pays {3}."),
        ("Nihil Spellbomb", "b713e49f-1b13-42d1-91f2-cc7a579e7614", "{T}, Sacrifice this artifact: Exile target player's graveyard.\nWhen this artifact is put into a graveyard from the battlefield, you may pay {B}. If you do, draw a card."),
        ("Plains", "bc71ebf6-2056-41f7-be35-b2e5c34afa99", "({T}: Add {W}.)"),
        ("Polluted Delta", "ef86989d-ce80-4e55-aece-7d11710eeffa", "{T}, Pay 1 life, Sacrifice this land: Search your library for an Island or Swamp card, put it onto the battlefield, then shuffle."),
        ("Prismatic Ending", "2cb98ca9-d7bb-416b-a17e-ee5f8e4d78f2", "Converge \u{2014} Exile target nonland permanent if its mana value is less than or equal to the number of colors of mana spent to cast this spell."),
        ("Psychic Frog", "e157ad1e-be35-47f3-92db-01799f8fb6a5", "Whenever this creature deals combat damage to a player or planeswalker, draw a card.\nDiscard a card: Put a +1/+1 counter on this creature.\nExile three cards from your graveyard: This creature gains flying until end of turn."),
        // Scryfall ends this text at the warp cost. The card keeps the reminder text.
        ("Quantum Riddler", "58582fac-4c42-4a1c-9ab1-4a892b500da4", "Flying\nWhen this creature enters, draw a card.\nAs long as you have one or fewer cards in hand, if you would draw one or more cards, you draw that many cards plus one instead.\nWarp {1}{U} (You may cast this card from your hand for its warp cost. Exile this creature at the beginning of the next end step, then you may cast it from exile on a later turn.)"),
        ("Shadowy Backstreet", "216a2a92-9ca3-4ca3-8af7-686c13b04290", "({T}: Add {W} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Solitude", "dcb9c2a7-ae54-4ddc-a567-640bf4bf4366", "Flash\nLifelink\nWhen this creature enters, exile up to one other target creature. That creature's controller gains life equal to its power.\nEvoke\u{2014}Exile a white card from your hand."),
        ("Spell Snare", "38877c68-b69b-4ee1-8e8f-5137a184a8f7", "Counter target spell with mana value 2."),
        ("Swamp", "56719f6a-1a6c-4c0a-8d21-18f7d7350b68", "({T}: Add {B}.)"),
        ("Teferi, Time Raveler", "ae7604bb-4818-45a3-960c-cf3d83f15964", "Each opponent can cast spells only any time they could cast a sorcery.\n+1: Until your next turn, you may cast sorcery spells as though they had flash.\n\u{2212}3: Return up to one target artifact, creature, or enchantment to its owner's hand. Draw a card."),
        ("Thoughtseize", "edd8d1e8-be43-4c38-bb3a-83081fbaf0b5", "Target player reveals their hand. You choose a nonland card from it. That player discards that card. You lose 2 life."),
        ("Undercity Sewers", "08d80efc-9542-4ba2-824c-c8615d8d07f2", "({T}: Add {U} or {B}.)\nThis land enters tapped.\nWhen this land enters, surveil 1. (Look at the top card of your library. You may put it into your graveyard.)"),
        ("Watery Grave", "fc9ec820-4245-4a96-b009-5308a818ca58", "({T}: Add {U} or {B}.)\nAs this land enters, you may pay 2 life. If you don't, it enters tapped."),
        ("Wrath of the Skies", "21efa6f2-3e7c-4576-b5a3-0b75b2843442", "You get X {E} (energy counters), then you may pay any amount of {E}. Destroy each artifact, creature, and enchantment with mana value less than or equal to the amount of {E} paid this way."),
];

#[test]
fn every_goryos_card_carries_its_scryfall_oracle_text() {
    for (name, oracle_id, text) in ORACLE {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn the_oracle_table_names_every_card_of_the_frozen_goryos_list() {
    for (name, _) in GORYOS_MAIN.iter().chain(GORYOS_SIDEBOARD.iter()) {
        assert!(ORACLE.iter().any(|(listed, _, _)| listed == name), "{name}");
    }
}
