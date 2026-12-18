use super::card_by_name;
use super::tests_decklists::{PONZA_MAIN, PONZA_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card the deck adds,
/// fetched for the frozen list (mtgtop8 deck 924640) on 2026-12-17.
#[test]
fn every_new_ponza_card_carries_its_scryfall_oracle_text() {
    let expected = [
        ("Avengers Disassembled", "34493cf5-7586-48ef-806d-57273b2ab034", "Choose one or both \u{2014}\n• Avengers Disassembled deals 3 damage to each creature.\n• Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle."),
        ("Castle Ardenvale", "f8f4fc60-725d-46d8-8e8f-e68e00d20589", "This land enters tapped unless you control a Plains.\n{T}: Add {W}.\n{2}{W}{W}, {T}: Create a 1/1 white Human creature token."),
        ("Cleansing Wildfire", "993b92f4-4160-4171-9e67-90dc935030fe", "Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.\nDraw a card."),
        ("Cori Mountain Monastery", "35c60b66-8c85-432e-90fe-99c19d21ed15", "This land enters tapped unless you control a Plains or an Island.\n{T}: Add {R}.\n{3}{R}, {T}: Exile the top card of your library. Until the end of your next turn, you may play that card."),
        ("Platinum Emperion", "bcd2f70c-36c2-44b2-9d4b-1000e9bb62b6", "Your life total can't change. (You can't gain or lose life. You can't pay any amount of life except 0.)"),
        ("Madcap Experiment", "684e2237-b860-45bf-a053-a02cc7ed1527", "Reveal cards from the top of your library until you reveal an artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. Madcap Experiment deals damage to you equal to the number of cards revealed this way."),
        ("Price of Freedom", "5e6faa98-cf55-430d-87ce-8085f68aa20a", "Destroy target artifact or land an opponent controls. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.\nDraw a card."),
        ("Path to Exile", "d683d985-9888-4d21-8b5f-69e69ce4a03b", "Exile target creature. Its controller may search their library for a basic land card, put that card onto the battlefield tapped, then shuffle."),
        ("Field of Ruin", "f825c98f-a327-440b-8c0d-ebe02e23bfb7", "{T}: Add {C}.\n{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. Each player searches their library for a basic land card, puts it onto the battlefield, then shuffles."),
        ("Demolition Field", "93953926-a644-49bb-9b5a-4c8f19114c7e", "{T}: Add {C}.\n{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. That land's controller may search their library for a basic land card, put it onto the battlefield, then shuffle. You may search your library for a basic land card, put it onto the battlefield, then shuffle."),
        ("Q, Stacking the Deck", "6866f0a4-5fe6-40d9-bbfc-6f116f4e415d", "When Q enters, shuffle your library, then exile cards from the top of your library until you exile a nonland card. That nonland card gains \"Exile a card from your hand: Create a copy of this card. You may cast the copy. Activate only during your turn and only if this card is exiled.\""),
        ("Sunken Citadel", "508189e1-9cef-4f9c-8ff1-078c99a0f603", "This land enters tapped. As it enters, choose a color.\n{T}: Add one mana of the chosen color.\n{T}: Add two mana of the chosen color. Spend this mana only to activate abilities of land sources."),
        ("Containment Priest", "8a76a9b9-3127-45fe-b20f-a8f643276281", "Flash\nIf a nontoken creature would enter and it wasn't cast, exile it instead."),
        ("Drannith Magistrate", "aadd10d0-6dd0-4bdc-8d93-ff08e29a5863", "Your opponents can't cast spells from anywhere other than their hands."),
        ("Wrath of God", "34515b16-c9a4-4f98-8c77-416a7a523407", "Destroy all creatures. They can't be regenerated."),
        ("Hexing Squelcher", "96c2d71e-0fc9-42aa-bc6b-6d0ae3f66f8b", "This spell can't be countered.\nWard\u{2014}Pay 2 life.\nSpells you control can't be countered.\nOther creatures you control have \"Ward\u{2014}Pay 2 life.\""),
    ];
    for (name, oracle_id, text) in expected {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, oracle_id, "{name}");
        assert_eq!(card.rules_text, text, "{name}");
    }
}

#[test]
fn every_card_in_the_frozen_ponza_list_has_an_oracle_id_and_text() {
    for (name, _) in PONZA_MAIN.iter().chain(PONZA_SIDEBOARD.iter()) {
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert!(!card.oracle_id.is_empty(), "{name}");
        assert!(!card.rules_text.is_empty(), "{name}");
    }
}
