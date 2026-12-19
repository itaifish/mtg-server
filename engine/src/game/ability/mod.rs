mod basic_land;
mod choice;
mod cost;
mod keyword_triggers;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::card::CardDefinition;
use super::continuous::{RuleAbility, StaticContinuous};
use super::counter::CounterType;
use super::effect::{Condition, Effect};
use super::event::{EventModification, TriggerEvent, TriggerFilter};
use super::mana::{Color, ManaProduction, ManaType};
use super::zone::ZoneType;

pub use basic_land::{
    intrinsic_land_ability, BASIC_LAND_TYPES, FOREST, ISLAND, MOUNTAIN, PLAINS, SWAMP,
};
pub use choice::Activation;
pub use cost::{costs_text, only_payment, AbilityCost};
pub use keyword_triggers::{
    keyword_triggers, noncreature_spell_cast, source_gets_until_end_of_turn,
};

const ONE_MANA: u32 = 1;

/// CR 702.61: the named counter that links an imprinted card to the
/// permanent that exiled it.
pub const IMPRINT_COUNTER_PREFIX: &str = "Imprint:";

/// CR 607.2a: the named counter that links a card to the permanent whose
/// ability exiled it ("a card exiled with this creature").
pub const EXILED_WITH_COUNTER_PREFIX: &str = "ExiledWith:";

/// CR 122.1: the luck counter Gemstone Caverns begins the game with.
pub const LUCK_COUNTER: &str = "luck";

/// The named counter that records a card name chosen for an ability.
pub const CARD_NAME_COUNTER_PREFIX: &str = "card-name:";

/// The named counter that records the card name chosen for a permanent.
pub fn chosen_name_counter(name: &str) -> CounterType {
    CounterType::Named(format!("{CARD_NAME_COUNTER_PREFIX}{name}"))
}

/// The named counter that records the color chosen for a permanent.
pub const CHOSEN_COLOR_COUNTER_PREFIX: &str = "color:";

/// CR 105.4: the named counter that records the color chosen as the
/// permanent entered.
pub fn chosen_color_counter(color: Color) -> CounterType {
    CounterType::Named(format!("{CHOSEN_COLOR_COUNTER_PREFIX}{color:?}"))
}

pub const CHOSEN_CREATURE_TYPE_COUNTER_PREFIX: &str = "creature-type:";

/// CR 205.3m: the named counter that records the creature type chosen as
/// the permanent entered.
pub fn chosen_creature_type_counter(creature_type: &str) -> CounterType {
    CounterType::Named(format!(
        "{CHOSEN_CREATURE_TYPE_COUNTER_PREFIX}{creature_type}"
    ))
}

/// CR 105.1
pub const COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

/// All abilities on a card, keyed by the zone they function in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivatedAbility {
    pub costs: Vec<AbilityCost>,
    pub effect: AbilityEffect,
    /// CR 605.3b: a mana ability does not use the stack and resolves immediately.
    pub is_mana_ability: bool,
    /// CR 602.5d: "Activate only as a sorcery".
    #[serde(default)]
    pub activate_only_as_sorcery: bool,
    /// CR 115.1b: "up to one target" can be activated with no target.
    #[serde(default)]
    pub target_optional: bool,
    /// CR 602.5: "Activate only if [condition]".
    #[serde(default)]
    pub condition: Option<Condition>,
    /// CR 116.1: a special action, such as plot (CR 116.2k). It does not
    /// use the stack and happens as its costs are paid.
    #[serde(default, skip_serializing_if = "is_false")]
    pub special_action: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl ActivatedAbility {
    /// "{T}: Add one mana of `mana_type`."
    pub fn tap_for(mana_type: ManaType) -> Self {
        Self::mana(
            vec![AbilityCost::TapSelf],
            vec![ManaProduction::new(mana_type, ONE_MANA)],
        )
    }

    /// CR 605.1a: an ability that adds `produced` as it is activated.
    pub fn mana(costs: Vec<AbilityCost>, produced: Vec<ManaProduction>) -> Self {
        Self {
            costs,
            effect: AbilityEffect::AddMana(produced),
            is_mana_ability: true,
            activate_only_as_sorcery: false,
            target_optional: false,
            condition: None,
            special_action: false,
        }
    }

    /// CR 106: a mana ability whose amount depends on `condition`, such as
    /// the Urza lands.
    pub fn mana_conditional(
        costs: Vec<AbilityCost>,
        base: Vec<ManaProduction>,
        bonus: Vec<ManaProduction>,
        condition: Condition,
    ) -> Self {
        Self {
            costs,
            effect: AbilityEffect::AddManaConditional {
                base,
                bonus,
                condition: Some(condition),
            },
            is_mana_ability: true,
            activate_only_as_sorcery: false,
            target_optional: false,
            condition: None,
            special_action: false,
        }
    }

    /// "Add one mana of any color" at the price of `costs`. The player
    /// picks the color by picking one of the five abilities.
    pub fn mana_of_any_color(costs: &[AbilityCost]) -> Vec<Self> {
        COLORS
            .iter()
            .map(|color| {
                Self::mana(
                    costs.to_vec(),
                    vec![ManaProduction::new(ManaType::from(*color), ONE_MANA)],
                )
            })
            .collect()
    }

    /// CR 602.2: an ability that goes on the stack.
    pub fn on_stack(costs: Vec<AbilityCost>, effect: Effect) -> Self {
        Self {
            costs,
            effect: AbilityEffect::Effect(Box::new(effect)),
            is_mana_ability: false,
            activate_only_as_sorcery: false,
            target_optional: false,
            condition: None,
            special_action: false,
        }
    }

    /// CR 606.2: a loyalty ability whose cost is `change` loyalty counters.
    pub fn loyalty(change: i32, effect: Effect) -> Self {
        Self::on_stack(vec![AbilityCost::Loyalty(change)], effect)
    }

    /// CR 606.3, 602.5d: some abilities can be activated only at sorcery
    /// speed.
    pub fn is_sorcery_speed(&self) -> bool {
        self.is_loyalty_ability() || self.activate_only_as_sorcery
    }

    /// CR 116.1: makes this a special action, which does not use the stack.
    pub fn without_stack(mut self) -> Self {
        self.special_action = true;
        self
    }

    /// Marks this ability as "Activate only as a sorcery".
    pub fn only_as_sorcery(mut self) -> Self {
        self.activate_only_as_sorcery = true;
        self
    }

    /// CR 602.5: the ability can be activated only while `condition` holds.
    pub fn only_if(mut self, condition: Condition) -> Self {
        self.condition = Some(condition);
        self
    }

    /// CR 605.1a: a mana ability that adds `produced` and then does
    /// `effect`.
    pub fn mana_with_effect(
        costs: Vec<AbilityCost>,
        produced: Vec<ManaProduction>,
        effect: Effect,
    ) -> Self {
        Self {
            costs,
            effect: AbilityEffect::AddManaWithEffect {
                produced,
                effect: Box::new(effect),
            },
            is_mana_ability: true,
            activate_only_as_sorcery: false,
            target_optional: false,
            condition: None,
            special_action: false,
        }
    }

    /// Marks this ability's one target as optional.
    pub fn optional_target(mut self) -> Self {
        self.target_optional = true;
        self
    }

    /// CR 606.2
    pub fn is_loyalty_ability(&self) -> bool {
        self.costs
            .iter()
            .any(|cost| matches!(cost, AbilityCost::Loyalty(_)))
    }
}

/// CR 603
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggeredAbility {
    pub trigger: TriggerEvent,
    pub filters: Vec<TriggerFilter>,
    pub effect: Effect,
    pub needs_targets: bool,
    /// CR 115.1b: "up to one target" can be put on the stack with no
    /// target.
    #[serde(default)]
    pub target_optional: bool,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityEffect {
    AddMana(Vec<ManaProduction>),
    /// CR 106: mana whose amount depends on the game, such as the Urza
    /// lands. The bonus applies when `condition` holds.
    AddManaConditional {
        base: Vec<ManaProduction>,
        bonus: Vec<ManaProduction>,
        condition: Option<Condition>,
    },
    Effect(Box<Effect>),
    /// CR 605.1a: a mana ability that also does something, such as a land
    /// that deals damage to its controller. CR 605.3b: the effect happens
    /// as the ability resolves, without the stack.
    AddManaWithEffect {
        produced: Vec<ManaProduction>,
        effect: Box<Effect>,
    },
}

/// The printed activated abilities plus, on the battlefield, the intrinsic
/// mana abilities of basic land types (CR 305.6). A land that already has
/// the ability of one of its types lists it once.
pub fn all_activated(definition: &CardDefinition, zone: ZoneType) -> Vec<ActivatedAbility> {
    let mut result = definition.abilities.activated_in(zone).to_vec();

    if zone == ZoneType::Battlefield {
        let intrinsic = definition
            .subtypes
            .iter()
            .filter_map(|subtype| intrinsic_land_ability(subtype));
        for ability in intrinsic {
            if !result.contains(&ability) {
                result.push(ability);
            }
        }
    }

    result
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_constructors;
#[cfg(test)]
mod tests_cost;
#[cfg(test)]
mod tests_cost_text;
#[cfg(test)]
mod tests_cost_text_counts;
#[cfg(test)]
mod tests_cost_text_subtypes;
#[cfg(test)]
mod tests_intrinsic_once;
#[cfg(test)]
mod tests_lookup;
