use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::game::ability::{
    all_activated, Abilities, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId, PlayerId, Supertype};
use crate::game::effect::{ControllerFilter, Filter, Selector};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::map_as_pairs;
use crate::game::zone::ZoneType;

mod cast_record;
mod delayed;
mod frozen;
mod layers;
mod rules;
mod statics;

pub use cast_record::CastRecord;
pub use delayed::DelayedTrigger;
pub use frozen::while_frozen;
pub(crate) use rules::CHOSEN_NUMBER_COUNTER_PREFIX;
pub use rules::{
    chosen_number_counter, class_level_counter, CastWindow, ControlRule, PonzaRule, RampRule,
    RuleAbility, RuleEffect, RuleEffectKind, SpellFilter,
};
#[cfg(test)]
pub use rules::{
    CostChanges, ACTIVATED_ABILITIES_CANT_BE_ACTIVATED, CANT_CAST_FROM_ZONE, CANT_CAST_SPELLS,
    SPELL_LIMIT_REACHED,
};
pub use statics::{StaticCondition, StaticContinuous};

use delayed::StepBatches;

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
    /// CR 611.2a: "until the end of your next turn". The effect ends in the
    /// cleanup step of the first turn of `player` after turn `made_on`.
    UntilEndOfNextTurn { player: PlayerId, made_on: u32 },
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
    /// CR 301.5a, 301.5f: the permanent the source is attached to.
    AttachedTo,
    /// CR 611.3a: the permanents that match `filters` with the
    /// characteristics the earlier layers gave them, such as "each creature
    /// you control that's white" (color is set in layer 5, CR 613.1e).
    Matching {
        controller: ControllerFilter,
        filters: Vec<Filter>,
    },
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
    /// CR 613.1f
    RemoveKeyword(Keyword),
    /// CR 613.1f: "This permanent gains '[ability]'."
    AddActivatedAbility(Box<ActivatedAbility>),
    /// CR 613.1f: the permanent gains a triggered ability.
    AddTriggeredAbility(Box<TriggeredAbility>),
    /// CR 613.1f, 614.1a: the permanent gains a replacement ability, such
    /// as "If this creature would die, exile it instead."
    AddReplacement(Box<StaticAbility>),
    /// CR 613.4c: +`power`/+`toughness` for each permanent `count` matches,
    /// from the point of view of the controller of the effect's source.
    ModifyPTPerCount {
        power: i32,
        toughness: i32,
        count: Selector,
    },
    /// CR 604.3, 613.4a: a characteristic-defining ability. Power is the
    /// number of card types among cards in the graveyard of the object's
    /// controller, and toughness is that number plus `toughness_bonus`.
    SetPTToCardTypesInGraveyard {
        toughness_bonus: i32,
    },
    /// CR 604.3, 613.4a: a characteristic-defining ability. Power and
    /// toughness are each the number of permanents `count` matches, from
    /// the point of view of the object's controller.
    SetPTToCount(Selector),
    /// CR 604.3, 613.4a: a characteristic-defining ability. Power and
    /// toughness are each `bonus` plus the number of permanents `count`
    /// matches, such as "1 plus the number of lands you control".
    SetPTToCountPlus {
        count: Selector,
        bonus: i32,
    },
    /// CR 613.4c: +`power`/+`toughness` for every `per` cards in the
    /// graveyard of the controller of the effect's source.
    ModifyPTPerCardsInGraveyard {
        power: i32,
        toughness: i32,
        per: u32,
    },
    /// CR 604.3, 613.4a: a characteristic-defining ability. Power and
    /// toughness are each the number of basic land types among lands the
    /// object's controller controls (domain, CR 207.2c).
    SetPTToDomain,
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
            Duration::UntilEndOfTurn
            | Duration::Indefinite
            | Duration::UntilNextTurn(_)
            | Duration::UntilEndOfNextTurn { .. } => true,
            Duration::WhileSourceOnBattlefield => battlefield.contains(&self.source),
        }
    }

    fn affected_objects(&self) -> &[ObjectId] {
        match &self.affected {
            AffectedSelector::Object(object_id) => std::slice::from_ref(object_id),
            AffectedSelector::Objects(objects) => objects,
            AffectedSelector::Source
            | AffectedSelector::Filter(_)
            | AffectedSelector::Matching { .. }
            | AffectedSelector::AttachedTo => &[],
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
        self.rule_effects.retain(|effect| {
            !matches!(&effect.duration, Duration::UntilNextTurn(player) if player == active_player)
        });
    }

    /// CR 611.2a: "until the end of your next turn" effects end in the
    /// cleanup step of that turn.
    pub fn expire_until_end_of_next_turn(&mut self, active_player: &str, turn_number: u32) {
        let ends = |duration: &Duration| {
            matches!(
                duration,
                Duration::UntilEndOfNextTurn { player, made_on }
                    if player == active_player && turn_number > *made_on
            )
        };
        self.effects.retain(|effect| !ends(&effect.duration));
        self.rule_effects.retain(|effect| !ends(&effect.duration));
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.effects.len()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_domain;
#[cfg(test)]
mod tests_frozen;
#[cfg(test)]
mod tests_keyword_counters;
#[cfg(test)]
mod tests_layers;
#[cfg(test)]
mod tests_per_count;
#[cfg(test)]
mod tests_rules;
#[cfg(test)]
mod tests_spell_filter_qualities;
#[cfg(test)]
mod tests_statics;
