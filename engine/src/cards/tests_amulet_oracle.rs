use super::card_by_name;
use super::tests_decklists::{AMULET_MAIN, AMULET_SIDEBOARD};

/// The Scryfall oracle text of every card the deck adds, fetched for the
/// frozen list (mtgtop8 deck 924449) on 2026-12-16.
#[test]
fn every_new_amulet_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Arboreal Grazer", "Reach\nWhen this creature enters, you may put a land card from your hand onto the battlefield tapped."),
        ("Tolaria West", "This land enters tapped.\n{T}: Add {U}.\nTransmute {1}{U}{U} ({1}{U}{U}, Discard this card: Search your library for a card with mana value 0, reveal it, put it into your hand, then shuffle. Transmute only as a sorcery.)"),
        ("Scapeshift", "Sacrifice any number of lands. Search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle."),
        ("Summoner's Pact", "Search your library for a green creature card, reveal it, put it into your hand, then shuffle.\nAt the beginning of your next upkeep, pay {2}{G}{G}. If you don't, you lose the game."),
        ("Crumbling Vestige", "This land enters tapped.\nWhen this land enters, add one mana of any color.\n{T}: Add {C}. ({C} represents colorless mana.)"),
        ("Simic Growth Chamber", "This land enters tapped.\nWhen this land enters, return a land you control to its owner's hand.\n{T}: Add {G}{U}."),
        ("Echoing Deeps", "You may have this land enter tapped as a copy of any land card in a graveyard, except it's a Cave in addition to its other types.\n{T}: Add {C}."),
        ("Primeval Titan", "Trample\nWhenever this creature enters or attacks, you may search your library for up to two land cards, put them onto the battlefield tapped, then shuffle."),
        ("Hanweir Battlements", "{T}: Add {C}.\n{R}, {T}: Target creature gains haste until end of turn.\n{3}{R}{R}, {T}: If you both own and control this land and a creature named Hanweir Garrison, exile them, then meld them into Hanweir, the Writhing Township."),
        ("Mirrorpool", "This land enters tapped.\n{T}: Add {C}.\n{2}{C}, {T}, Sacrifice this land: Copy target instant or sorcery spell you control. You may choose new targets for the copy.\n{4}{C}, {T}, Sacrifice this land: Create a token that's a copy of target creature you control."),
        ("Gruul Turf", "This land enters tapped.\nWhen this land enters, return a land you control to its owner's hand.\n{T}: Add {R}{G}."),
        ("Green Sun's Zenith", "Search your library for a green creature card with mana value X or less, put it onto the battlefield, then shuffle. Shuffle Green Sun's Zenith into its owner's library."),
        ("Spelunking", "When this enchantment enters, draw a card, then you may put a land card from your hand onto the battlefield. If you put a Cave onto the battlefield this way, you gain 4 life.\nLands you control enter untapped."),
        ("Cultivator Colossus", "Trample\nCultivator Colossus's power and toughness are each equal to the number of lands you control.\nWhen this creature enters, you may put a land card from your hand onto the battlefield tapped. If you do, draw a card and repeat this process."),
        ("Amulet of Vigor", "Whenever a permanent you control enters tapped, untap it."),
        ("Boseiju, Who Endures", "{T}: Add {G}.\nChannel \u{2014} {1}{G}, Discard this card: Destroy target artifact, enchantment, or nonbasic land an opponent controls. That player may search their library for a land card with a basic land type, put it onto the battlefield, then shuffle. This ability costs {1} less to activate for each legendary creature you control."),
        ("Dryad Arbor", "(This land isn't a spell, it's affected by summoning sickness, and it has \"{T}: Add {G}.\")"),
        ("Vesuva", "You may have this land enter tapped as a copy of any land on the battlefield."),
        ("Yavimaya, Cradle of Growth", "Each land is a Forest in addition to its other land types."),
        ("Roiling Canopy", "This land enters tapped.\nWhenever a Forest you control enters, if you control at least five other Forests, target creature you control gets +3/+3 until end of turn.\n{T}: Add {G}."),
        ("Genesis Device", "When Genesis Device enters, search your library for a basic land card or Planet card, put it onto the battlefield tapped, then shuffle.\n{3}{G}{G}, {T}, Sacrifice Genesis Device: Sacrifice any number of lands you control, then search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle. Activate only as a sorcery."),
        ("Sakura-Tribe Scout", "{T}: You may put a land card from your hand onto the battlefield."),
        ("Skyline Cascade", "This land enters tapped.\nWhen this land enters, target creature an opponent controls doesn't untap during its controller's next untap step.\n{T}: Add {U}."),
        ("Ba Sing Se", "This land enters tapped unless you control a basic land.\n{T}: Add {G}.\n{2}{G}, {T}: Earthbend 2. Activate only as a sorcery. (Target land you control becomes a 0/0 creature with haste that's still a land. Put two +1/+1 counters on it. When it dies or is exiled, return it to the battlefield tapped.)"),
        ("Relic of Progenitus", "{T}: Target player exiles a card from their graveyard.\n{1}, Exile this artifact: Exile all graveyards. Draw a card."),
        ("Force of Vigor", "If it's not your turn, you may exile a green card from your hand rather than pay this spell's mana cost.\nDestroy up to two target artifacts and/or enchantments."),
        ("Choke", "Islands don't untap during their controllers' untap steps."),
        ("Boil", "Destroy all Islands."),
        ("Firespout", "Firespout deals 3 damage to each creature without flying if {R} was spent to cast this spell and 3 damage to each creature with flying if {G} was spent to cast this spell. (Do both if {R}{G} was spent.)"),
    ];
    for (name, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_amulet_list_is_registered() {
    for (name, _) in AMULET_MAIN.iter().chain(AMULET_SIDEBOARD.iter()) {
        assert!(card_by_name(name).is_some(), "{name} is not registered");
    }
}
