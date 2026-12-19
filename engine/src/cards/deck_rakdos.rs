//! Rakdos Delirium: the fourth Modern deck (mtgtop8 deck 923565).

use crate::game::card::CardDefinition;
use crate::game::effect::extended::ExtendedCondition;
use crate::game::effect::Condition;

mod cycling;
mod delirium;
mod hate;
mod lands;
mod phoenix;
mod planeswalkers;
mod spells;

pub(super) use cycling::cycling;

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

/// CR 207.2c: delirium counts four or more card types.
pub(super) const DELIRIUM_CARD_TYPES: u32 = 4;

/// Delirium: "if there are four or more card types among cards in your
/// graveyard".
pub(super) fn delirium() -> Condition {
    Condition::Extended(ExtendedCondition::CardTypesInGraveyardAtLeast(
        DELIRIUM_CARD_TYPES,
    ))
}

/// Revolt: "if a permanent left the battlefield under your control this
/// turn".
fn revolt() -> Condition {
    Condition::Extended(ExtendedCondition::PermanentLeftBattlefieldThisTurn)
}
