//! Pinnacle Affinity: the third Modern deck (mtgtop8 deck 923679).

use super::builders::card_type;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::ExtendedCondition;
use crate::game::effect::{Condition, ControllerFilter, Selector};

mod artifacts;
mod creatures;
mod enchantments;
mod equipment;
mod lands;
mod saga;
mod salvage_titan;
mod spells;
mod tokens;

pub(super) use equipment::{equip, equipment, equipped_gets, equipped_has};
pub(super) use lands::pay_life_or_tapped;
#[cfg(test)]
pub(super) use tokens::drone;

/// CR 207.2c: metalcraft counts three or more artifacts.
const METALCRAFT_ARTIFACTS: u32 = 3;

pub(super) fn cards() -> Vec<CardDefinition> {
    let mut cards = vec![];
    cards.extend(creatures::cards());
    cards.push(salvage_titan::salvage_titan());
    cards.extend(artifacts::cards());
    cards.extend(equipment::cards());
    cards.extend(lands::cards());
    cards.extend(spells::cards());
    cards.push(saga::urzas_saga());
    cards.push(enchantments::weapons_manufacturing());
    cards
}

/// The artifacts the controller controls.
fn your_artifacts() -> Selector {
    Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![card_type(CardType::Artifact)],
    }
}

/// Metalcraft: "if you control three or more artifacts".
fn metalcraft() -> Condition {
    Condition::Extended(ExtendedCondition::ControlsAtLeast {
        selector: your_artifacts(),
        count: METALCRAFT_ARTIFACTS,
    })
}
