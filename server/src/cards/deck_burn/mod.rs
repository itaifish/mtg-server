//! Burn: the twentieth Modern deck (mtgtop8 deck 924748).

use crate::game::card::CardDefinition;
use crate::game::effect::extended::{ExtendedTargetKind, TargetController};
use crate::game::effect::TargetKind;

mod creatures;
mod permanents;
mod sideboard;
mod spells;
mod texts;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(spells::cards());
    cards.extend(creatures::cards());
    cards.extend(permanents::cards());
    cards.extend(sideboard::cards());
    cards
}

/// CR 115.1: "target [kind] that player controls".
fn controlled_by(kind: TargetKind, player: TargetController) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::ControlledBy {
        kind: Box::new(kind),
        player,
    })
}
