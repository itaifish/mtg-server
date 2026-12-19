//! Domain Zoo: the thirteenth Modern deck (mtgtop8 deck 921894).

use crate::game::card::CardDefinition;

mod creatures;
mod enchantments;
mod lands;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(lands::cards());
    cards.extend(creatures::cards());
    cards.extend(enchantments::cards());
    cards.extend(spells::cards());
    cards
}
