use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ability::Abilities;
use super::counter::{CounterEntry, CounterType, PtModifier};
use super::effect::{Effect, TokenDefinition};
use super::keyword::Keyword;
use super::mana::{Color, ManaCost};

/// Identifies one object in one game. Two copies of the same card have
/// different ids.
pub type ObjectId = u64;
pub type PlayerId = String;

/// CR 122.1b: each keyword counter and the keyword it grants. Decayed,
/// exalted, and shadow counters have no entry because `Keyword` has no such
/// variants.
static KEYWORD_COUNTERS: [(CounterType, Keyword); 12] = [
    (CounterType::Flying, Keyword::Flying),
    (CounterType::FirstStrike, Keyword::FirstStrike),
    (CounterType::DoubleStrike, Keyword::DoubleStrike),
    (CounterType::Deathtouch, Keyword::Deathtouch),
    (CounterType::Haste, Keyword::Haste),
    (CounterType::Hexproof, Keyword::Hexproof),
    (CounterType::Indestructible, Keyword::Indestructible),
    (CounterType::Lifelink, Keyword::Lifelink),
    (CounterType::Menace, Keyword::Menace),
    (CounterType::Reach, Keyword::Reach),
    (CounterType::Trample, Keyword::Trample),
    (CounterType::Vigilance, Keyword::Vigilance),
];

/// CR 205
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CardType {
    /// CR 301
    Artifact,
    /// CR 310
    Battle,
    /// CR 302
    Creature,
    /// CR 303
    Enchantment,
    /// CR 304
    Instant,
    /// CR 305
    Land,
    /// CR 306
    Planeswalker,
    /// CR 307
    Sorcery,
    /// CR 308
    Tribal,
}

impl CardType {
    /// CR 110.4
    pub fn is_permanent(self) -> bool {
        matches!(
            self,
            Self::Artifact
                | Self::Battle
                | Self::Creature
                | Self::Enchantment
                | Self::Land
                | Self::Planeswalker
        )
    }
}

/// CR 205.4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Supertype {
    Basic,
    Legendary,
    Snow,
    World,
}

/// CR 109.3
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CardDefinition {
    pub name: String,
    /// The Scryfall oracle id, used to look up the card image.
    pub oracle_id: String,
    pub mana_cost: Option<ManaCost>,
    pub colors: Vec<Color>,
    pub card_types: Vec<CardType>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<Supertype>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    /// CR 306.5
    pub loyalty: Option<u32>,
    /// CR 310.4
    pub defense: Option<u32>,
    pub rules_text: String,
    /// CR 113: keyed by the zone each ability functions in. The intrinsic
    /// mana abilities of basic land types are not stored here.
    /// `ability::all_activated()` adds them.
    pub abilities: Abilities,
    /// CR 702: the keyword abilities printed on the card.
    pub keywords: BTreeMap<Keyword, u32>,
    /// What an instant or sorcery does when it resolves.
    pub spell_effect: Option<Effect>,
    pub token_source: Option<TokenDefinition>,
}

impl From<TokenDefinition> for CardDefinition {
    fn from(td: TokenDefinition) -> Self {
        Self {
            name: td.name.clone(),
            card_types: td.card_types.clone(),
            subtypes: td.subtypes.clone(),
            colors: td.colors.clone(),
            power: td.power,
            toughness: td.toughness,
            keywords: td.keywords.clone(),
            abilities: td.abilities.clone(),
            token_source: Some(td),
            ..Default::default()
        }
    }
}

/// CR 109.1: one card or token in one game.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardInstance {
    pub id: ObjectId,
    /// CR 108.3
    pub owner: PlayerId,
    /// CR 108.4, 110.2: always `Some`. Read it through `controller()`.
    pub controller: Option<PlayerId>,
    pub definition: CardDefinition,
    pub tapped: bool,
    /// CR 302.6: true until the start of the controller's next turn.
    pub summoning_sick: bool,
    /// CR 120.3e: removed in each cleanup step.
    pub damage_marked: u32,
    /// CR 122
    pub counters: Vec<CounterEntry>,
    /// CR 702: starts as a copy of the definition's keywords. Effects can
    /// change it.
    pub keywords: BTreeMap<Keyword, u32>,
    /// CR 310.8
    pub protector: Option<PlayerId>,
}

impl CardInstance {
    pub fn new(id: ObjectId, owner: impl Into<PlayerId>, definition: CardDefinition) -> Self {
        let owner = owner.into();
        let keywords = definition.keywords.clone();
        Self {
            id,
            controller: Some(owner.clone()),
            owner,
            definition,
            tapped: false,
            summoning_sick: true,
            damage_marked: 0,
            counters: vec![],
            keywords,
            protector: None,
        }
    }

    /// CR 108.4, 110.2
    pub fn controller(&self) -> &PlayerId {
        self.controller.as_ref().unwrap_or(&self.owner)
    }

    /// CR 302.6: haste removes summoning sickness.
    pub fn is_summoning_sick(&self) -> bool {
        self.summoning_sick && !self.has_keyword(&Keyword::Haste)
    }

    /// CR 122.1b: a keyword counter grants its keyword.
    pub fn has_keyword(&self, keyword: &Keyword) -> bool {
        self.keywords.get(keyword).copied().unwrap_or(0) > 0
            || KEYWORD_COUNTERS
                .iter()
                .any(|(counter, granted)| granted == keyword && self.counter_count(counter) > 0)
    }

    /// CR 122.1a
    pub fn effective_power(&self) -> Option<i32> {
        self.definition
            .power
            .map(|base| base + self.total_pt_modifier().power)
    }

    /// CR 122.1a
    pub fn effective_toughness(&self) -> Option<i32> {
        self.definition
            .toughness
            .map(|base| base + self.total_pt_modifier().toughness)
    }

    fn total_pt_modifier(&self) -> PtModifier {
        self.counters
            .iter()
            .filter_map(|entry| {
                entry.counter_type.pt_modifier().map(|m| PtModifier {
                    power: m.power * entry.count as i32,
                    toughness: m.toughness * entry.count as i32,
                })
            })
            .fold(
                PtModifier {
                    power: 0,
                    toughness: 0,
                },
                |acc, m| PtModifier {
                    power: acc.power + m.power,
                    toughness: acc.toughness + m.toughness,
                },
            )
    }

    /// CR 122.1b
    pub fn keyword_counters(&self) -> Vec<&CounterType> {
        self.counters
            .iter()
            .filter(|e| e.counter_type.grants_keyword() && e.count > 0)
            .map(|e| &e.counter_type)
            .collect()
    }

    pub fn counter_count(&self, counter_type: &CounterType) -> u32 {
        self.counters
            .iter()
            .find(|e| e.counter_type == *counter_type)
            .map(|e| e.count)
            .unwrap_or(0)
    }

    pub fn add_counters(&mut self, counter_type: CounterType, amount: u32) {
        if let Some(entry) = self
            .counters
            .iter_mut()
            .find(|e| e.counter_type == counter_type)
        {
            entry.count += amount;
        } else {
            self.counters.push(CounterEntry {
                counter_type,
                count: amount,
            });
        }
    }

    /// Returns how many counters were removed, which is fewer than `amount`
    /// if the object has fewer.
    pub fn remove_counters(&mut self, counter_type: &CounterType, amount: u32) -> u32 {
        if let Some(entry) = self
            .counters
            .iter_mut()
            .find(|e| e.counter_type == *counter_type)
        {
            let removed = amount.min(entry.count);
            entry.count -= removed;
            removed
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_controller;
#[cfg(test)]
mod tests_keyword_counters;
