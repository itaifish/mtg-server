use super::registry_cards;
use crate::game::card::{CardDefinition, CardType};
use crate::game::mana::{ManaCost, ManaSymbol};

/// The registry cards whose Scryfall `mana_cost` is `{0}`.
const ZERO_COST_CARDS: [&str; 7] = [
    "Mishra's Bauble",
    "Claws of Gix",
    "Welding Jar",
    "Mox Opal",
    "Tormod's Crypt",
    "Summoner's Pact",
    "Pact of Negation",
];

/// The nonland registry cards whose Scryfall `mana_cost` is empty on the
/// front face.
const NO_COST_CARDS: [&str; 3] = ["Living End", "Inevitable Betrayal", "Lotus Bloom"];

const ZERO: ManaSymbol = ManaSymbol::Generic(0);

/// Each face of each registry card, with whether the face is printed with
/// no mana cost. The back face of a transforming double-faced card is.
fn faces() -> Vec<(&'static CardDefinition, bool)> {
    let mut faces = Vec::new();
    for card in registry_cards() {
        let is_land = |face: &CardDefinition| face.card_types.contains(&CardType::Land);
        let no_cost = is_land(card) || NO_COST_CARDS.contains(&card.name.as_str());
        faces.push((card, no_cost));
        if let Some(back) = card.back_face.as_deref() {
            faces.push((back, is_land(back) || !card.modal));
        }
    }
    faces
}

fn is_printed_zero(cost: &ManaCost) -> bool {
    cost.symbols == [ZERO]
}

// CR 202.1
#[test]
fn every_card_printed_with_a_zero_cost_stores_it() {
    for (face, _) in faces() {
        let listed = ZERO_COST_CARDS.contains(&face.name.as_str());
        let stores_zero = face.mana_cost.as_ref().is_some_and(is_printed_zero);
        assert_eq!(stores_zero, listed, "{}: {:?}", face.name, face.mana_cost);
    }
}

// CR 202.1b
#[test]
fn every_card_printed_with_no_cost_stores_none() {
    for (face, no_cost) in faces() {
        assert_eq!(
            face.mana_cost.is_none(),
            no_cost,
            "{}: {:?}",
            face.name,
            face.mana_cost
        );
    }
}

#[test]
fn no_card_stores_an_empty_cost() {
    for (face, _) in faces() {
        let empty = face
            .mana_cost
            .as_ref()
            .is_some_and(|cost| cost.symbols.is_empty());
        assert!(!empty, "{}", face.name);
    }
}

#[test]
fn every_listed_card_is_in_the_registry() {
    let names: Vec<&str> = faces().iter().map(|(face, _)| face.name.as_str()).collect();
    for name in ZERO_COST_CARDS.iter().chain(NO_COST_CARDS.iter()) {
        assert!(names.contains(name), "{name}");
    }
}
