//! Rakdos Delirium: the fourth Modern deck (mtgtop8 deck 923565).

use crate::game::card::CardDefinition;

mod cycling;
mod delirium;
mod hate;
mod lands;
mod phoenix;
mod planeswalkers;
mod spells;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(delirium::cards());
    cards.extend(cycling::cards());
    cards.extend(phoenix::cards());
    cards.extend(hate::cards());
    cards.extend(planeswalkers::cards());
    cards.extend(lands::cards());
    cards.extend(spells::cards());
    cards
}
