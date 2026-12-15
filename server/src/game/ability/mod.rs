mod basic_land;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::card::{CardDefinition, ObjectId};
use super::continuous::{RuleAbility, StaticContinuous};
use super::effect::Effect;
use super::event::{EventModification, TriggerEvent, TriggerFilter};
use super::mana::{ManaProduction, ManaType};
use super::zone::ZoneType;

pub use basic_land::{intrinsic_land_ability, FOREST, ISLAND, MOUNTAIN, PLAINS, SWAMP};

const ONE_MANA: u32 = 1;

/// All abilities on a card, keyed by the zone they function in.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Abilities {
    pub activated: HashMap<ZoneType, Vec<ActivatedAbility>>,
    pub triggered: HashMap<ZoneType, Vec<TriggeredAbility>>,
    pub static_abilities: HashMap<ZoneType, Vec<StaticAbility>>,
}

impl Abilities {
    pub fn activated_in(&self, zone: ZoneType) -> &[ActivatedAbility] {
        in_zone(&self.activated, zone)
    }

    pub fn triggered_in(&self, zone: ZoneType) -> &[TriggeredAbility] {
        in_zone(&self.triggered, zone)
    }

    pub fn static_in(&self, zone: ZoneType) -> &[StaticAbility] {
        in_zone(&self.static_abilities, zone)
    }
}

fn in_zone<T>(by_zone: &HashMap<ZoneType, Vec<T>>, zone: ZoneType) -> &[T] {
    by_zone.get(&zone).map_or(&[], Vec::as_slice)
}

/// CR 604
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StaticAbility {
    /// CR 614
    Replacement {
        applies_to: TriggerEvent,
        filters: Vec<TriggerFilter>,
        modification: EventModification,
        /// CR 614.15, 616.1a: self-replacement effects apply first.
        is_self_replacement: bool,
    },
    /// CR 611.3
    Continuous(StaticContinuous),
    Rule(RuleAbility),
}

/// CR 602
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivatedAbility {
    pub costs: Vec<AbilityCost>,
    pub effect: AbilityEffect,
    /// CR 605.3b: a mana ability does not use the stack and resolves immediately.
    pub is_mana_ability: bool,
}

impl ActivatedAbility {
    /// "{T}: Add one mana of `mana_type`."
    pub fn tap_for(mana_type: ManaType) -> Self {
        Self {
            costs: vec![AbilityCost::TapSelf],
            effect: AbilityEffect::AddMana(vec![ManaProduction::new(mana_type, ONE_MANA)]),
            is_mana_ability: true,
        }
    }
}

/// CR 603
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TriggeredAbility {
    pub trigger: TriggerEvent,
    pub filters: Vec<TriggerFilter>,
    pub effect: Effect,
    pub needs_targets: bool,
    pub description: String,
}

/// CR 118
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityCost {
    TapSelf,
    Mana(Vec<ManaType>),
    SacrificeSelf,
    Sacrifice(ObjectId),
    Exile(ObjectId),
    PayLife(u32),
    Discard(ObjectId),
    /// CR 701.43a
    ExertSelf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AbilityEffect {
    AddMana(Vec<ManaProduction>),
    Effect(Box<Effect>),
}

/// The printed activated abilities plus, on the battlefield, the intrinsic
/// mana abilities of basic land types (CR 305.6).
pub fn all_activated(definition: &CardDefinition, zone: ZoneType) -> Vec<ActivatedAbility> {
    let mut result = definition.abilities.activated_in(zone).to_vec();

    if zone == ZoneType::Battlefield {
        result.extend(
            definition
                .subtypes
                .iter()
                .filter_map(|subtype| intrinsic_land_ability(subtype)),
        );
    }

    result
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_lookup;
