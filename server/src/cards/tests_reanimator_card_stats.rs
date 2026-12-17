//! The mana cost, power and toughness, and loyalty of Fallaji Archaeologist
//! and The Theorist, as Scryfall lists them.

use super::card_by_name;
use crate::game::card::{CardType, Supertype};

#[test]
fn fallaji_archaeologist_is_a_one_and_blue_zero_three_human_scout() {
    let card = card_by_name("Fallaji Archaeologist").unwrap();
    let cost = card.mana_cost.as_ref().unwrap().symbol_strings();
    assert_eq!(cost, ["{1}", "{U}"]);
    assert_eq!((card.power, card.toughness), (Some(0), Some(3)));
    assert_eq!(card.card_types, [CardType::Creature]);
    assert_eq!(card.subtypes, ["Human", "Scout"]);
    assert!(card.supertypes.is_empty());
}

#[test]
fn the_theorist_is_a_two_and_two_blue_legendary_jace_with_three_loyalty() {
    let card = card_by_name("The Theorist, Jace Beleren").unwrap();
    let cost = card.mana_cost.as_ref().unwrap().symbol_strings();
    assert_eq!(cost, ["{2}", "{U}", "{U}"]);
    assert_eq!(card.loyalty, Some(3));
    assert_eq!(card.card_types, [CardType::Planeswalker]);
    assert_eq!(card.subtypes, ["Jace"]);
    assert_eq!(card.supertypes, [Supertype::Legendary]);
}
