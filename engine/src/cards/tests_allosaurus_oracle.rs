use super::card_by_name;
use super::tests_decklists::{ALLOSAURUS_MAIN, ALLOSAURUS_SIDEBOARD};

const DISCIPLE: &str = "Disciple of Freyalise";
const GARDEN: &str = "Garden of Freyalise";
const GARDEN_TEXT: &str =
    "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {G}.";

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 924328) on 2026-12-17.
#[test]
fn every_new_allosaurus_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Abhorrent Oculus", "b1a0e129-27f0-4a09-b00d-497e18777306", "As an additional cost to cast this spell, exile six cards from your graveyard.\nFlying\nAt the beginning of each opponent's upkeep, manifest dread. (Look at the top two cards of your library. Put one onto the battlefield face down as a 2/2 creature and the other into your graveyard. Turn it face up any time for its mana cost if it's a creature card.)"),
        ("Allosaurus Rider", "176508ba-c107-4694-8dd7-ea34fca3b299", "You may exile two green cards from your hand rather than pay this spell's mana cost.\nAllosaurus Rider's power and toughness are each equal to 1 plus the number of lands you control."),
        ("Disciple of Freyalise", "2699005b-a471-429f-a9d8-fbf2077ee2fd", "When this creature enters, you may sacrifice another creature. If you do, you gain X life and draw X cards, where X is that creature's power."),
        ("Eldritch Evolution", "0f77c0c9-4dc4-489a-b547-e93287c4d1a5", "As an additional cost to cast this spell, sacrifice a creature.\nSearch your library for a creature card with mana value X or less, where X is 2 plus the sacrificed creature's mana value. Put that card onto the battlefield, then shuffle. Exile Eldritch Evolution."),
        ("Elesh Norn, Grand Cenobite", "958d71ff-c9f7-46f0-96ca-79e7f4d65a16", "Vigilance\nOther creatures you control get +2/+2.\nCreatures your opponents control get -2/-2."),
        ("Fanatic of Rhonas", "7973820b-fdaf-46ec-9e3e-d4c0e77b5067", "{T}: Add {G}.\nFerocious \u{2014} {T}: Add {G}{G}{G}{G}. Activate only if you control a creature with power 4 or greater.\nEternalize {2}{G}{G} ({2}{G}{G}, Exile this card from your graveyard: Create a token that's a copy of it, except it's a 4/4 black Zombie Snake Druid with no mana cost. Eternalize only as a sorcery.)"),
        ("Gemstone Caverns", "c0adbddc-b070-4c5f-afe0-0474c72a9251", "If this card is in your opening hand and you're not the starting player, you may begin the game with Gemstone Caverns on the battlefield with a luck counter on it. If you do, exile a card from your hand.\n{T}: Add {C}. If Gemstone Caverns has a luck counter on it, instead add one mana of any color."),
        ("Ghalta, Stampede Tyrant", "b8f16311-be5a-4648-b024-849a61dff0bc", "Trample\nWhen Ghalta enters, put any number of creature cards from your hand onto the battlefield."),
        ("Hooting Mandrills", "70e35385-6129-4bd1-861c-df04469566b7", "Delve (Each card you exile from your graveyard while casting this spell pays for {1}.)\nTrample"),
        ("Neoform", "420c6dcf-966d-4a4c-a0ef-23037ab8b325", "As an additional cost to cast this spell, sacrifice a creature.\nSearch your library for a creature card with mana value equal to 1 plus the sacrificed creature's mana value, put that card onto the battlefield with an additional +1/+1 counter on it, then shuffle."),
        ("Nourishing Shoal", "2aa0e0e5-cb6d-4518-8eff-d29f935486e0", "You may exile a green card with mana value X from your hand rather than pay this spell's mana cost.\nYou gain X life."),
        ("Pact of Negation", "f3e213a4-ba5a-468a-93b3-c0a34e1bd725", "Counter target spell.\nAt the beginning of your next upkeep, pay {3}{U}{U}. If you don't, you lose the game."),
        ("Planar Genesis", "b368121b-9984-4a01-8d35-d1e4a8a87539", "Look at the top four cards of your library. You may put a land card from among them onto the battlefield tapped. If you don't, put a card from among them into your hand. Put the rest on the bottom of your library in a random order."),
        ("Test of Courage", "101b2387-58a1-4ef9-8395-0024713e217b", "Choose one \u{2014}\n• Alter the Past \u{2014} Exile target card from a graveyard. You gain 2 life.\n• Obliterate the Transwarp Network \u{2014} Destroy target artifact or enchantment with mana value 3 or less."),
        ("Ureni, the Song Unending", "1c995c80-3301-409b-822b-9297aa260823", "Flying, protection from white and from black\nWhen Ureni enters, it deals X damage divided as you choose among any number of target creatures and/or planeswalkers your opponents control, where X is the number of lands you control."),
        ("Veil of Summer", "002965be-a36f-4a09-9ce0-c6535bca1703", "Draw a card if an opponent has cast a blue or black spell this turn. Spells you control can't be countered this turn. You and permanents you control gain hexproof from blue and from black until end of turn. (You and they can't be the targets of blue or black spells or abilities your opponents control.)"),
        ("Xenagos, God of Revels", "cb15a8dd-57fe-466f-847e-66476b690a1f", "Indestructible\nAs long as your devotion to red and green is less than seven, Xenagos isn't a creature.\nAt the beginning of combat on your turn, another target creature you control gains haste and gets +X/+X until end of turn, where X is that creature's power."),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_allosaurus_list_has_an_oracle_id_and_text() {
    for (name, _) in ALLOSAURUS_MAIN.iter().chain(ALLOSAURUS_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}

#[test]
fn disciple_of_freyalise_has_garden_of_freyalise_as_its_land_face() {
    let disciple = card_by_name(DISCIPLE).unwrap();
    let garden = disciple.back_face.as_deref().unwrap();

    assert!(disciple.modal);
    assert_eq!(garden.name, GARDEN);
    assert_eq!(garden.rules_text, GARDEN_TEXT);
    assert_eq!(garden.oracle_id, disciple.oracle_id);
}
