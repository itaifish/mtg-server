use std::collections::BTreeMap;
use std::mem;

use serde::{Deserialize, Serialize};

use super::ability::Abilities;
use super::casting::CastingRules;
use super::counter::{CounterEntry, CounterType, PtModifier};
use super::effect::extended::ObjectEpoch;
use super::effect::{Effect, TokenDefinition};
use super::keyword::Keyword;
use super::mana::{Color, ManaCost};
use super::map_as_pairs;

mod stored_definition;

#[cfg(any(test, feature = "test-support"))]
pub use stored_definition::test_shape::write_as;
pub use stored_definition::{
    set_write_shape, RegistryStamp, WriteShape, STORE_CARDS_BY_NAME_ENV_VAR,
};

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
    #[serde(with = "map_as_pairs")]
    pub keywords: BTreeMap<Keyword, u32>,
    /// What an instant or sorcery does when it resolves.
    pub spell_effect: Option<Effect>,
    pub token_source: Option<TokenDefinition>,
    /// CR 601.2: alternative and additional costs, modes, and limits on
    /// when the card can be cast.
    #[serde(default)]
    pub casting: CastingRules,
    /// CR 712: the back face of a double-faced card.
    #[serde(default)]
    pub back_face: Option<Box<CardDefinition>>,
    /// CR 712.1: the card is a modal double-faced card. Its back face is
    /// played or cast in place of the front face, and the card does not
    /// transform.
    #[serde(default)]
    pub modal: bool,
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
    #[serde(with = "stored_definition")]
    pub definition: CardDefinition,
    #[serde(default, skip_serializing_if = "omits_false")]
    pub tapped: bool,
    /// CR 302.6: true until the start of the controller's next turn.
    #[serde(default = "starts_summoning_sick", skip_serializing_if = "omits_true")]
    pub summoning_sick: bool,
    /// CR 120.3e: removed in each cleanup step.
    #[serde(default, skip_serializing_if = "omits_zero")]
    pub damage_marked: u32,
    /// CR 122
    #[serde(default, skip_serializing_if = "omits_empty")]
    pub counters: Vec<CounterEntry>,
    /// CR 608.2h: the counters the object had as it last left the
    /// battlefield, for an effect that reads its last known information.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_battlefield_counters: Vec<CounterEntry>,
    /// CR 702: starts as a copy of the definition's keywords. Effects can
    /// change it.
    #[serde(
        default,
        with = "map_as_pairs",
        skip_serializing_if = "omits_no_keywords"
    )]
    pub keywords: BTreeMap<Keyword, u32>,
    /// CR 306.5b: loyalty counters on a planeswalker.
    #[serde(default, skip_serializing_if = "omits_zero")]
    pub loyalty_counters: u32,
    /// CR 310.4b: defense counters on a battle.
    #[serde(default, skip_serializing_if = "omits_zero")]
    pub defense_counters: u32,
    /// CR 704.5h: a source with deathtouch dealt damage since the last
    /// state-based action check.
    #[serde(default, skip_serializing_if = "omits_false")]
    pub damaged_by_deathtouch: bool,
    /// CR 613.7d: when this object last entered the zone it is in.
    #[serde(default, skip_serializing_if = "omits_zero_timestamp")]
    pub zone_timestamp: u64,
    /// CR 310.8
    #[serde(default, skip_serializing_if = "omits_none")]
    pub protector: Option<PlayerId>,
    /// CR 712: true while the back face is up on the battlefield.
    #[serde(default, skip_serializing_if = "omits_false")]
    pub transformed: bool,
    /// CR 712: the face that is down while `transformed` is true.
    #[serde(
        default,
        serialize_with = "stored_definition::serialize_face",
        deserialize_with = "stored_definition::deserialize_face",
        skip_serializing_if = "omits_none"
    )]
    pub other_face: Option<Box<CardDefinition>>,
    /// CR 301.5: the permanent this Equipment is attached to, at the stay on
    /// the battlefield it had when the Equipment became attached.
    #[serde(default, skip_serializing_if = "omits_none")]
    pub attached_to: Option<ObjectEpoch>,
    /// CR 707.10: a copy of a spell. It has no card, and it ceases to exist
    /// when it leaves the stack (CR 707.10a).
    #[serde(default, skip_serializing_if = "omits_false")]
    pub is_copy: bool,
    /// CR 702.103: the permanent entered as an Aura attached to
    /// `attached_to`. While this is true the printed creature is an Aura.
    #[serde(default, skip_serializing_if = "omits_false")]
    pub is_bestowed: bool,
    /// CR 114: an emblem in the command zone. It is not a card.
    #[serde(default, skip_serializing_if = "omits_false")]
    pub is_emblem: bool,
    /// CR 707.2, 400.7: the card this permanent is while it is a copy of
    /// another card. The permanent is that card again in its next zone.
    #[serde(
        default,
        serialize_with = "stored_definition::serialize_face",
        deserialize_with = "stored_definition::deserialize_face",
        skip_serializing_if = "Option::is_none"
    )]
    pub copied_card: Option<Box<CardDefinition>>,
    /// CR 400.7: the id the card had when it was created, once the card has
    /// become a new object under a fresh id in a hidden zone. Read it through
    /// `copy_key()`. Both stored shapes leave it out until it is set, so a
    /// row saved before the field existed writes back unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_id: Option<ObjectId>,
}

// Each of these leaves a field with its starting value out of a row that
// stores cards by name. The other shape writes every field, because a
// build from before cards were stored by name needs some of them.

fn omits_false(value: &bool) -> bool {
    stored_definition::omits_defaults() && !value
}

fn omits_true(value: &bool) -> bool {
    stored_definition::omits_defaults() && *value
}

fn omits_zero(value: &u32) -> bool {
    stored_definition::omits_defaults() && *value == 0
}

fn omits_zero_timestamp(value: &u64) -> bool {
    stored_definition::omits_defaults() && *value == 0
}

fn omits_empty<T>(value: &[T]) -> bool {
    stored_definition::omits_defaults() && value.is_empty()
}

fn omits_no_keywords(value: &BTreeMap<Keyword, u32>) -> bool {
    stored_definition::omits_defaults() && value.is_empty()
}

fn omits_none<T>(value: &Option<T>) -> bool {
    stored_definition::omits_defaults() && value.is_none()
}

fn starts_summoning_sick() -> bool {
    true
}

impl CardInstance {
    pub fn new(id: ObjectId, owner: impl Into<PlayerId>, definition: CardDefinition) -> Self {
        let owner = owner.into();
        let keywords = definition.keywords.clone();
        let loyalty_counters = definition.loyalty.unwrap_or(0);
        let defense_counters = definition.defense.unwrap_or(0);
        Self {
            id,
            controller: Some(owner.clone()),
            owner,
            definition,
            tapped: false,
            summoning_sick: true,
            damage_marked: 0,
            counters: vec![],
            left_battlefield_counters: vec![],
            keywords,
            loyalty_counters,
            defense_counters,
            damaged_by_deathtouch: false,
            zone_timestamp: 0,
            protector: None,
            transformed: false,
            other_face: None,
            attached_to: None,
            is_copy: false,
            is_bestowed: false,
            is_emblem: false,
            copied_card: None,
            first_id: None,
        }
    }

    /// CR 701.27a: turn the card over so its other face is up.
    pub fn transform(&mut self) {
        if self.transformed {
            if let Some(front) = self.other_face.take() {
                self.definition = *front;
                self.transformed = false;
            }
            self.keywords = self.definition.keywords.clone();
            return;
        }
        if let Some(back) = self.definition.back_face.clone() {
            self.other_face = Some(Box::new(mem::replace(&mut self.definition, *back)));
            self.transformed = true;
        }
        self.keywords = self.definition.keywords.clone();
    }

    /// The face whose mana value the object has. CR 712.8e: a transformed
    /// permanent takes it from its front face. CR 712.8f: a modal
    /// double-faced permanent has only the characteristics of the face that
    /// is up.
    pub fn front_face(&self) -> &CardDefinition {
        match (&self.other_face, self.transformed) {
            (Some(front), true) if !front.modal => front,
            _ => &self.definition,
        }
    }

    /// CR 712.12: the card is a modal double-faced card in hand
    /// whose land face is the back face.
    pub fn has_modal_land_back(&self) -> bool {
        !self.transformed
            && self.definition.modal
            && !self.definition.card_types.contains(&CardType::Land)
            && self
                .definition
                .back_face
                .as_ref()
                .is_some_and(|back| back.card_types.contains(&CardType::Land))
    }

    /// CR 712.14a: a double-faced card that leaves the battlefield has its
    /// front face up in the next zone.
    pub fn reset_to_front_face(&mut self) {
        if let Some(front) = self.other_face.take() {
            self.definition = *front;
        }
        self.transformed = false;
        self.keywords = self.definition.keywords.clone();
    }

    /// CR 707.2: the permanent takes `copiable` as its characteristics,
    /// and keeps the card it is for when it leaves the battlefield.
    pub fn become_copy(&mut self, copiable: CardDefinition) {
        let original = mem::replace(&mut self.definition, copiable);
        self.copied_card.get_or_insert(Box::new(original));
        self.keywords = self.definition.keywords.clone();
    }

    /// CR 400.7: a copy that leaves the battlefield is the card it was.
    pub fn end_copy(&mut self) {
        if let Some(original) = self.copied_card.take() {
            self.definition = *original;
            self.keywords = self.definition.keywords.clone();
        }
    }

    /// The id that names this physical card for the whole game: the id it
    /// was created with, which a new id in a hidden zone does not change.
    pub fn copy_key(&self) -> ObjectId {
        self.first_id.unwrap_or(self.id)
    }

    /// CR 400.7: the card becomes a new object under `renewed`, and keeps
    /// its copy key.
    pub(crate) fn renew_id(&mut self, renewed: ObjectId) {
        self.first_id = Some(self.copy_key());
        self.id = renewed;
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
            || self
                .keyword_counter_grants()
                .any(|granted| granted == *keyword)
    }

    /// CR 122.1b: the keywords granted by keyword counters on this object.
    pub(crate) fn keyword_counter_grants(&self) -> impl Iterator<Item = Keyword> + '_ {
        KEYWORD_COUNTERS
            .iter()
            .filter(|(counter, _)| self.counter_count(counter) > 0)
            .map(|(_, granted)| granted.clone())
    }

    pub fn is_creature(&self) -> bool {
        self.definition.card_types.contains(&CardType::Creature)
    }

    /// CR 111.1: a token is created by an effect rather than being a card.
    pub fn is_token(&self) -> bool {
        self.definition.token_source.is_some()
    }

    pub fn total_loyalty(&self) -> u32 {
        self.loyalty_counters + self.counter_count(&CounterType::Loyalty)
    }

    pub fn total_defense(&self) -> u32 {
        self.defense_counters + self.counter_count(&CounterType::Defense)
    }

    pub fn remove_loyalty(&mut self, amount: u32) {
        let from_counters = amount.min(self.counter_count(&CounterType::Loyalty));
        self.remove_counters(&CounterType::Loyalty, from_counters);
        self.loyalty_counters = self.loyalty_counters.saturating_sub(amount - from_counters);
    }

    pub fn remove_defense(&mut self, amount: u32) {
        let from_counters = amount.min(self.counter_count(&CounterType::Defense));
        self.remove_counters(&CounterType::Defense, from_counters);
        self.defense_counters = self.defense_counters.saturating_sub(amount - from_counters);
    }

    pub fn is_bestowed(&self) -> bool {
        self.is_bestowed
    }

    /// CR 122.1a
    pub fn effective_power(&self) -> Option<i32> {
        self.definition
            .power
            .map(|base| base + self.pt_counter_modifier().power)
    }

    /// CR 122.1a
    pub fn effective_toughness(&self) -> Option<i32> {
        self.definition
            .toughness
            .map(|base| base + self.pt_counter_modifier().toughness)
    }

    pub(crate) fn pt_counter_modifier(&self) -> PtModifier {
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
