use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::game::ability::{all_activated, Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId, PlayerId, Supertype};
use crate::game::effect::ControllerFilter;
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::map_as_pairs;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

mod cast_record;
mod delayed;
mod rules;
mod statics;

pub use cast_record::CastRecord;
pub use delayed::DelayedTrigger;
pub use rules::{CastWindow, RuleAbility, RuleEffect, RuleEffectKind};
#[cfg(test)]
pub use rules::{
    CostChanges, SpellFilter, CANT_CAST_FROM_ZONE, CANT_CAST_SPELLS, SPELL_LIMIT_REACHED,
};
pub use statics::{StaticCondition, StaticContinuous};

use delayed::StepBatches;
use statics::has_static_continuous;

/// CR 205.3i: the land types. A land that gets a new basic land type keeps
/// every subtype that is not on this list.
const LAND_TYPES: [&str; 16] = [
    "Cave",
    "Desert",
    "Forest",
    "Gate",
    "Island",
    "Lair",
    "Locus",
    "Mine",
    "Mountain",
    "Plains",
    "Power-Plant",
    "Sphere",
    "Swamp",
    "Tower",
    "Town",
    "Urza's",
];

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
    /// CR 611.2a: an effect with no stated end lasts while the affected
    /// permanent stays the same object.
    Indefinite,
    /// "Until your next turn" for the player who created the effect.
    UntilNextTurn(PlayerId),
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
    /// "Other creatures you control": the source is not affected.
    #[serde(default)]
    pub exclude_source: bool,
}

impl AffectedFilter {
    fn matches(
        &self,
        card: &CardInstance,
        effective: &EffectiveCard,
        source_id: ObjectId,
        source: &str,
    ) -> bool {
        if self.exclude_source && card.id == source_id {
            return false;
        }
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
    /// CR 613.4b: set both values to the object's mana value.
    SetPTToManaValue,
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
    /// CR 305.7: the land gets these basic land types in place of its land
    /// types, and loses the abilities of its rules text. It applies in
    /// layer 4. The mana abilities of the new types are intrinsic.
    SetLandTypes(Vec<String>),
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
    /// CR 400.7: when each affected object entered the battlefield. The
    /// effect does not follow an object that left and came back.
    #[serde(default)]
    pub affected_epochs: BTreeMap<ObjectId, u64>,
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
            affected_epochs: BTreeMap::new(),
        }
    }

    pub fn applies(&self, battlefield: &BTreeSet<ObjectId>) -> bool {
        match self.duration {
            Duration::UntilEndOfTurn | Duration::Indefinite | Duration::UntilNextTurn(_) => true,
            Duration::WhileSourceOnBattlefield => battlefield.contains(&self.source),
        }
    }

    fn affected_objects(&self) -> &[ObjectId] {
        match &self.affected {
            AffectedSelector::Object(object_id) => std::slice::from_ref(object_id),
            AffectedSelector::Objects(objects) => objects,
            AffectedSelector::Source | AffectedSelector::Filter(_) => &[],
        }
    }

    /// CR 611.2a: an effect with no stated end is over when no object it
    /// affects is on the battlefield.
    fn is_spent(&self, battlefield: &BTreeSet<ObjectId>) -> bool {
        self.duration == Duration::Indefinite
            && !self
                .affected_objects()
                .iter()
                .any(|object_id| battlefield.contains(object_id))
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
    #[serde(with = "map_as_pairs")]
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
    /// CR 603.7
    #[serde(default)]
    delayed: Vec<DelayedTrigger>,
    #[serde(default)]
    next_delayed_id: u64,
    #[serde(default)]
    step_batches: StepBatches,
    /// Effects of resolved spells and abilities that change what players
    /// can do.
    #[serde(default)]
    rule_effects: Vec<RuleEffect>,
    /// CR 601.2: how each spell on the stack, and each permanent that was
    /// a spell, was cast.
    #[serde(default)]
    cast_records: BTreeMap<ObjectId, CastRecord>,
}

impl ContinuousEffects {
    /// CR 613.7b: a resolving effect gets its timestamp when it is created.
    pub fn add(&mut self, mut effect: ContinuousEffect) {
        effect.timestamp = self.take_timestamp();
        self.effects.push(effect);
    }

    #[cfg(test)]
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
        battlefield: &'a BTreeSet<ObjectId>,
    ) -> impl Iterator<Item = &'a ContinuousEffect> {
        self.effects
            .iter()
            .filter(move |effect| effect.applies(battlefield))
    }

    /// CR 514.2: until-end-of-turn effects end during cleanup. Static
    /// effects whose source left the battlefield are removed with them.
    pub fn cleanup_end_of_turn(&mut self, battlefield: &BTreeSet<ObjectId>) {
        self.effects.retain(|effect| {
            effect.duration != Duration::UntilEndOfTurn
                && effect.applies(battlefield)
                && !effect.is_spent(battlefield)
        });
        self.rule_effects
            .retain(|effect| effect.duration != Duration::UntilEndOfTurn);
        self.cast_records
            .retain(|object_id, record| record.is_spell() || battlefield.contains(object_id));
        self.step_batches = StepBatches::default();
    }

    /// CR 611.2b: "until your next turn" effects end as that turn starts.
    pub fn expire_until_next_turn(&mut self, active_player: &str) {
        self.effects.retain(|effect| {
            !matches!(&effect.duration, Duration::UntilNextTurn(player) if player == active_player)
        });
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.effects.len()
    }
}

impl GameState {
    /// CR 613: the computed characteristics of `object_id`, or `None` if the
    /// object is not in the game. An object that is not on the battlefield
    /// has its printed characteristics.
    pub fn effective_card(&self, object_id: ObjectId) -> Option<EffectiveCard> {
        self.characteristics(object_id, &self.layered_effects(), false)
    }

    /// CR 614.12: the characteristics that `object_id` would have on the
    /// battlefield. Replacement effects that change how it enters read
    /// these.
    pub fn effective_card_as_entering(&self, object_id: ObjectId) -> Option<EffectiveCard> {
        self.characteristics(object_id, &self.layered_effects(), true)
    }

    pub fn has_effective_keyword(&self, object_id: ObjectId, keyword: &Keyword) -> bool {
        self.effective_card(object_id)
            .is_some_and(|card| card.has_keyword(keyword))
    }

    /// CR 611.2c: adds the effect of a resolving spell or ability. The
    /// objects it names are affected only while they stay the permanents
    /// they are now.
    pub fn add_continuous_effect(&mut self, mut effect: ContinuousEffect) {
        effect.affected_epochs = effect
            .affected_objects()
            .iter()
            .filter_map(|object_id| {
                let card = self.objects.get(object_id)?;
                Some((*object_id, card.zone_timestamp))
            })
            .collect();
        self.continuous_effects.add(effect);
    }

    /// Every continuous effect that applies now: the stored effects of
    /// resolved spells and abilities, and the effects of the static
    /// abilities of permanents (CR 611.3).
    fn layered_effects(&self) -> Vec<ContinuousEffect> {
        let mut effects: Vec<ContinuousEffect> = self
            .continuous_effects
            .active(&self.battlefield)
            .cloned()
            .collect();
        let statics = self.static_effects();
        if statics.is_empty() {
            return effects;
        }

        // CR 613.6: a static ability that another effect removed has no
        // effect. One pass with every static ability shows which sources
        // keep theirs.
        let mut with_statics = effects.clone();
        with_statics.extend(statics.iter().cloned());
        effects.extend(statics.into_iter().filter(|effect| {
            self.characteristics(effect.source, &with_statics, false)
                .is_some_and(|source| has_static_continuous(&source.abilities))
        }));
        effects
    }

    fn characteristics(
        &self,
        object_id: ObjectId,
        effects: &[ContinuousEffect],
        as_entering: bool,
    ) -> Option<EffectiveCard> {
        let card = self.objects.get(&object_id)?;
        let mut effective = EffectiveCard::from_printed(card);

        if as_entering || self.battlefield.contains(&object_id) {
            for layer in Layer::ORDER {
                let mut in_layer: Vec<&ContinuousEffect> = effects
                    .iter()
                    .filter(|effect| effect.layer == layer)
                    .collect();
                in_layer.sort_by_key(|effect| (effect.timestamp, effect.source));
                for effect in in_layer {
                    if self.effect_affects(effect, card, &effective) {
                        apply(self, card.id, effect, layer, &mut effective);
                    }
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

    fn effect_affects(
        &self,
        effect: &ContinuousEffect,
        card: &CardInstance,
        effective: &EffectiveCard,
    ) -> bool {
        let same_object = effect
            .affected_epochs
            .get(&card.id)
            .is_none_or(|epoch| *epoch == card.zone_timestamp);
        match &effect.affected {
            AffectedSelector::Source => effect.source == card.id,
            AffectedSelector::Object(affected) => *affected == card.id && same_object,
            AffectedSelector::Objects(objects) => objects.contains(&card.id) && same_object,
            AffectedSelector::Filter(filter) => {
                let Some(source) = self.objects.get(&effect.source) else {
                    return false;
                };
                filter.matches(card, effective, effect.source, source.controller())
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

fn apply(
    state: &GameState,
    object_id: ObjectId,
    effect: &ContinuousEffect,
    layer: Layer,
    effective: &mut EffectiveCard,
) {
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
        (Layer::Type, Modification::SetLandTypes(land_types)) => {
            if !effective.card_types.contains(&CardType::Land) {
                return;
            }
            effective
                .subtypes
                .retain(|subtype| !LAND_TYPES.contains(&subtype.as_str()));
            effective.subtypes.extend(land_types.iter().cloned());
            effective.keywords.clear();
            effective.abilities = Abilities::default();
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
        (Layer::PowerToughnessB, Modification::SetPTToManaValue) => {
            let mana_value = i32::try_from(state.mana_value(object_id)).unwrap_or(i32::MAX);
            effective.power = Some(mana_value);
            effective.toughness = Some(mana_value);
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
#[cfg(test)]
mod tests_rules;
#[cfg(test)]
mod tests_statics;
