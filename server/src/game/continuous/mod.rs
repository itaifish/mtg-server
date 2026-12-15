use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::game::ability::{all_activated, Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId, Supertype};
use crate::game::effect::ControllerFilter;
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// CR 613.1: the layers in which continuous effects are applied. Layers 1
/// through 3 have no implementation yet. The four power and toughness
/// sublayers are 613.4a through 613.4d.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layer {
    Copy,
    Control,
    Text,
    Type,
    Color,
    Ability,
    PowerToughnessA,
    PowerToughnessB,
    PowerToughnessC,
    PowerToughnessD,
}

impl Layer {
    pub const ORDER: [Layer; 10] = [
        Layer::Copy,
        Layer::Control,
        Layer::Text,
        Layer::Type,
        Layer::Color,
        Layer::Ability,
        Layer::PowerToughnessA,
        Layer::PowerToughnessB,
        Layer::PowerToughnessC,
        Layer::PowerToughnessD,
    ];

    /// CR 613.1: 7 for each power and toughness sublayer.
    pub fn number(self) -> u8 {
        match self {
            Layer::Copy => 1,
            Layer::Control => 2,
            Layer::Text => 3,
            Layer::Type => 4,
            Layer::Color => 5,
            Layer::Ability => 6,
            Layer::PowerToughnessA
            | Layer::PowerToughnessB
            | Layer::PowerToughnessC
            | Layer::PowerToughnessD => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duration {
    /// CR 611.2a: the effect ends as the turn ends, in the cleanup step.
    UntilEndOfTurn,
    /// CR 611.2b: the effect applies only while its source is on the
    /// battlefield.
    WhileSourceOnBattlefield,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AffectedFilter {
    pub controller: ControllerFilter,
    /// Empty matches every card type.
    pub card_types: Vec<CardType>,
    /// Empty matches every subtype.
    pub subtypes: Vec<String>,
    /// Empty matches every supertype.
    pub supertypes: Vec<Supertype>,
    pub excluded_supertypes: Vec<Supertype>,
}

impl AffectedFilter {
    fn matches(&self, card: &CardInstance, effective: &EffectiveCard, source: &str) -> bool {
        let controller_matches = match self.controller {
            ControllerFilter::You => card.controller() == source,
            ControllerFilter::Opponent => card.controller() != source,
            ControllerFilter::Any => true,
        };
        let type_matches = self.card_types.is_empty()
            || self
                .card_types
                .iter()
                .any(|card_type| effective.card_types.contains(card_type));
        let subtype_matches = self.subtypes.is_empty()
            || self
                .subtypes
                .iter()
                .any(|subtype| effective.subtypes.contains(subtype));
        let supertype_matches = self
            .supertypes
            .iter()
            .all(|supertype| effective.supertypes.contains(supertype));
        let excluded = self
            .excluded_supertypes
            .iter()
            .any(|supertype| effective.supertypes.contains(supertype));
        controller_matches && type_matches && subtype_matches && supertype_matches && !excluded
    }
}

/// The objects a continuous effect applies to. A resolving spell or ability
/// that affects a fixed group uses `Objects`, snapshotted when it resolves
/// (CR 611.2c). A static ability uses `Filter`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AffectedSelector {
    Source,
    Object(ObjectId),
    Objects(Vec<ObjectId>),
    Filter(AffectedFilter),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modification {
    SetPT {
        power: i32,
        toughness: i32,
    },
    ModifyPT {
        power: i32,
        toughness: i32,
    },
    AddKeyword(Keyword),
    RemoveAbilities,
    SetTypes {
        card_types: Option<Vec<CardType>>,
        subtypes: Option<Vec<String>>,
        supertypes: Option<Vec<Supertype>>,
    },
    AddTypes {
        card_types: Vec<CardType>,
        subtypes: Vec<String>,
        supertypes: Vec<Supertype>,
    },
    SetColors(Vec<Color>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinuousEffect {
    pub source: ObjectId,
    pub layer: Layer,
    pub duration: Duration,
    pub affected: AffectedSelector,
    pub modification: Modification,
    /// CR 613.7: earlier effects apply first within a layer.
    pub timestamp: u64,
}

impl ContinuousEffect {
    pub fn new(
        source: ObjectId,
        layer: Layer,
        duration: Duration,
        affected: AffectedSelector,
        modification: Modification,
    ) -> Self {
        Self {
            source,
            layer,
            duration,
            affected,
            modification,
            timestamp: 0,
        }
    }

    pub fn applies(&self, battlefield: &std::collections::BTreeSet<ObjectId>) -> bool {
        match self.duration {
            Duration::UntilEndOfTurn => true,
            Duration::WhileSourceOnBattlefield => battlefield.contains(&self.source),
        }
    }
}

/// CR 613: the computed characteristics of an object after layers 4, 5, 6
/// and 7. `abilities` follows the `CardDefinition` convention: intrinsic
/// mana abilities of land types are not stored, so use `activated_abilities`
/// to include them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectiveCard {
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub card_types: Vec<CardType>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<Supertype>,
    pub colors: Vec<Color>,
    pub keywords: BTreeMap<Keyword, u32>,
    pub abilities: Abilities,
}

impl EffectiveCard {
    pub fn has_keyword(&self, keyword: &Keyword) -> bool {
        self.keywords.get(keyword).copied().unwrap_or(0) > 0
    }

    pub fn is_creature(&self) -> bool {
        self.card_types.contains(&CardType::Creature)
    }

    /// The effective activated abilities, including the intrinsic mana
    /// abilities of the effective land types (CR 305.6).
    pub fn activated_abilities(&self, zone: ZoneType) -> Vec<ActivatedAbility> {
        let definition = CardDefinition {
            card_types: self.card_types.clone(),
            subtypes: self.subtypes.clone(),
            supertypes: self.supertypes.clone(),
            abilities: self.abilities.clone(),
            ..Default::default()
        };
        all_activated(&definition, zone)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContinuousEffects {
    #[serde(default)]
    effects: Vec<ContinuousEffect>,
    #[serde(default)]
    next_timestamp: u64,
}

impl ContinuousEffects {
    /// CR 613.7b: a resolving effect gets its timestamp when it is created.
    pub fn add(&mut self, mut effect: ContinuousEffect) {
        effect.timestamp = self.take_timestamp();
        self.effects.push(effect);
    }

    pub fn add_with_timestamp(&mut self, mut effect: ContinuousEffect, timestamp: u64) {
        effect.timestamp = timestamp;
        self.next_timestamp = self.next_timestamp.max(timestamp + 1);
        self.effects.push(effect);
    }

    /// CR 613.7d: objects also get a timestamp when they enter a zone.
    pub fn take_timestamp(&mut self) -> u64 {
        let timestamp = self.next_timestamp.max(1);
        self.next_timestamp = timestamp + 1;
        timestamp
    }

    pub fn active<'a>(
        &'a self,
        battlefield: &'a std::collections::BTreeSet<ObjectId>,
    ) -> impl Iterator<Item = &'a ContinuousEffect> {
        self.effects
            .iter()
            .filter(move |effect| effect.applies(battlefield))
    }

    /// CR 514.2: until-end-of-turn effects end during cleanup. Static
    /// effects whose source left the battlefield are removed with them.
    pub fn cleanup_end_of_turn(&mut self, battlefield: &std::collections::BTreeSet<ObjectId>) {
        self.effects.retain(|effect| {
            effect.duration != Duration::UntilEndOfTurn && effect.applies(battlefield)
        });
    }

    pub fn len(&self) -> usize {
        self.effects.len()
    }
}

impl GameState {
    /// CR 613: the computed characteristics of `object_id`, or `None` if the
    /// object is not in the game.
    pub fn effective_card(&self, object_id: ObjectId) -> Option<EffectiveCard> {
        let card = self.objects.get(&object_id)?;
        let mut effective = EffectiveCard::from_printed(card);

        for layer in Layer::ORDER {
            let mut effects: Vec<&ContinuousEffect> = self
                .continuous_effects
                .active(&self.battlefield)
                .filter(|effect| effect.layer == layer)
                .collect();
            effects.sort_by_key(|effect| effect.timestamp);
            for effect in effects {
                if self.effect_affects(effect, object_id, &effective) {
                    apply(effect, layer, &mut effective);
                }
            }
        }

        // CR 613.4c: +1/+1 and -1/-1 counters apply in layer 7c.
        if let Some(power) = effective.power {
            let modifier = card.pt_counter_modifier();
            effective.power = Some(power + modifier.power);
            effective.toughness = effective
                .toughness
                .map(|toughness| toughness + modifier.toughness);
        }
        Some(effective)
    }

    pub fn has_effective_keyword(&self, object_id: ObjectId, keyword: &Keyword) -> bool {
        self.effective_card(object_id)
            .is_some_and(|card| card.has_keyword(keyword))
    }

    fn effect_affects(
        &self,
        effect: &ContinuousEffect,
        object_id: ObjectId,
        effective: &EffectiveCard,
    ) -> bool {
        if !self.battlefield.contains(&object_id) {
            return false;
        }
        match &effect.affected {
            AffectedSelector::Source => effect.source == object_id,
            AffectedSelector::Object(affected) => *affected == object_id,
            AffectedSelector::Objects(objects) => objects.contains(&object_id),
            AffectedSelector::Filter(filter) => {
                let Some(card) = self.objects.get(&object_id) else {
                    return false;
                };
                let Some(source) = self.objects.get(&effect.source) else {
                    return false;
                };
                filter.matches(card, effective, source.controller())
            }
        }
    }
}

impl EffectiveCard {
    fn from_printed(card: &CardInstance) -> Self {
        let definition = &card.definition;
        let mut keywords = card.keywords.clone();
        // CR 613.1f: keyword counters apply in layer 6.
        for keyword in card.keyword_counter_grants() {
            *keywords.entry(keyword).or_insert(0) += 1;
        }
        Self {
            power: definition.power,
            toughness: definition.toughness,
            card_types: definition.card_types.clone(),
            subtypes: definition.subtypes.clone(),
            supertypes: definition.supertypes.clone(),
            colors: definition.colors.clone(),
            keywords,
            abilities: definition.abilities.clone(),
        }
    }
}

fn apply(effect: &ContinuousEffect, layer: Layer, effective: &mut EffectiveCard) {
    match (layer, &effect.modification) {
        (
            Layer::Type,
            Modification::SetTypes {
                card_types,
                subtypes,
                supertypes,
            },
        ) => {
            if let Some(card_types) = card_types {
                effective.card_types = card_types.clone();
            }
            if let Some(subtypes) = subtypes {
                effective.subtypes = subtypes.clone();
            }
            if let Some(supertypes) = supertypes {
                effective.supertypes = supertypes.clone();
            }
        }
        (
            Layer::Type,
            Modification::AddTypes {
                card_types,
                subtypes,
                supertypes,
            },
        ) => {
            for card_type in card_types {
                if !effective.card_types.contains(card_type) {
                    effective.card_types.push(*card_type);
                }
            }
            for subtype in subtypes {
                if !effective.subtypes.contains(subtype) {
                    effective.subtypes.push(subtype.clone());
                }
            }
            for supertype in supertypes {
                if !effective.supertypes.contains(supertype) {
                    effective.supertypes.push(*supertype);
                }
            }
        }
        (Layer::Color, Modification::SetColors(colors)) => {
            effective.colors = colors.clone();
        }
        (Layer::Ability, Modification::AddKeyword(keyword)) => {
            *effective.keywords.entry(keyword.clone()).or_insert(0) += 1;
        }
        (Layer::Ability, Modification::RemoveAbilities) => {
            effective.keywords.clear();
            effective.abilities = Abilities::default();
        }
        (
            Layer::PowerToughnessA | Layer::PowerToughnessB,
            Modification::SetPT { power, toughness },
        ) => {
            effective.power = Some(*power);
            effective.toughness = Some(*toughness);
        }
        (Layer::PowerToughnessC, Modification::ModifyPT { power, toughness }) => {
            if let Some(current) = effective.power {
                effective.power = Some(current + *power);
            }
            if let Some(current) = effective.toughness {
                effective.toughness = Some(current + *toughness);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_layers;
