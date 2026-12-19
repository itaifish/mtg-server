use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ability::{Abilities, Activation};
use super::card::{CardDefinition, CardType, ObjectId, Supertype};
use super::counter::CounterType;
use super::keyword::Keyword;
use super::mana::{Color, ManaCost, ManaType};
use super::map_as_pairs;
use super::state::AttackTarget;
use super::zone::ZoneType;

pub mod allosaurus;
pub mod belcher;
pub mod blink;
pub mod burn;
pub mod combo;
pub mod control;
pub mod domain;
pub mod eldrazi;
pub mod entry;
pub mod esper;
pub mod extended;
pub mod living_end;
mod names;
pub mod ponza;
pub mod ramp;
pub mod reanimator;
pub mod supplemental;
mod targets;
pub mod tempo;
pub mod toolbox;
pub mod valakut;

pub use targets::target_requirements;
pub(crate) use targets::{visit_player_spec, visit_target_spec};

use extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ExtendedValue,
};

/// One node of the tree that says what a spell or ability does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    DealDamage {
        amount: Value,
        target: TargetSpec,
    },

    GainLife {
        amount: Value,
        player: PlayerSpec,
    },
    /// CR 119.3a: loss of life is not damage.
    LoseLife {
        amount: Value,
        player: PlayerSpec,
    },

    DrawCards {
        count: Value,
        player: PlayerSpec,
    },
    Discard {
        count: Value,
        player: PlayerSpec,
    },
    Mill {
        count: Value,
        player: PlayerSpec,
    },

    AddMana {
        mana_type: ManaType,
        amount: Value,
        player: PlayerSpec,
    },

    Destroy {
        target: TargetSpec,
    },
    Exile {
        target: TargetSpec,
    },
    Bounce {
        target: TargetSpec,
    },
    Tap {
        target: TargetSpec,
    },
    Untap {
        target: TargetSpec,
    },

    AddCounters {
        target: TargetSpec,
        counter: CounterType,
        count: Value,
    },
    RemoveCounters {
        target: TargetSpec,
        counter: CounterType,
        count: Value,
    },

    ModifyPowerToughness {
        target: TargetSpec,
        power: i32,
        toughness: i32,
    },

    Counter {
        target: TargetSpec,
    },

    Sequence(Vec<Effect>),
    ForEach {
        selector: Selector,
        effect: Box<Effect>,
    },
    Conditional {
        condition: Condition,
        then_effect: Box<Effect>,
        else_effect: Option<Box<Effect>>,
    },
    Choose {
        count: u32,
        options: Vec<Effect>,
    },

    /// CR 107.14
    GainEnergy {
        amount: Value,
        player: PlayerSpec,
    },

    CreateToken {
        token: TokenSource,
        count: Value,
        player: PlayerSpec,
    },

    /// CR 701.23: search a library for cards that match `filter`, then put
    /// them in `destination`. The searching player may find fewer cards.
    SearchLibrary {
        filter: LibraryFilter,
        destination: ZoneType,
        count: u32,
        reveal: bool,
        tapped: bool,
        shuffle: bool,
    },
    /// CR 701.22a
    Scry {
        count: Value,
        player: PlayerSpec,
    },
    /// CR 701.25a
    Surveil {
        count: Value,
        player: PlayerSpec,
    },
    /// CR 508.4: create tokens tapped and attacking a player or
    /// planeswalker chosen as they enter.
    CreateTokenAttacking {
        token: TokenSource,
        count: Value,
        player: PlayerSpec,
    },
    /// CR 701.47a: amass `subtype` `count`.
    Amass {
        subtype: String,
        count: Value,
        player: PlayerSpec,
    },

    /// Internal continuation of a library search. The player picks one
    /// card at a time so the answer can be carried in the effect.
    SearchStep(SearchState),
    /// Internal continuation of scry and surveil.
    LookStep(LookState),
    /// Internal continuation of a non-mana activation whose cost needs a
    /// choice.
    ActivateStep(Activation),
    /// Internal: the chosen object pays the next cost of the activation.
    ActivateChosen {
        activation: Activation,
        object_id: ObjectId,
    },
    /// Internal: put one card found by a search in its destination.
    SearchPlace {
        search: SearchState,
        index: usize,
    },
    /// Internal: finish a scry or surveil after its ordering decisions.
    FinishLook(LookState),
    /// Internal: set the tapped status of an object that just entered.
    SetTapped {
        object_id: ObjectId,
        tapped: bool,
    },
    /// Internal: create one token that enters tapped and attacking
    /// `target`, then create the tokens that are left.
    SetAttacking {
        token: TokenSource,
        remaining: u32,
        player: PlayerSpec,
        target: AttackTarget,
    },
    /// Internal: finish putting a token into combat after an entry
    /// replacement decision.
    AddAttacker {
        token: TokenSource,
        token_id: ObjectId,
        remaining: u32,
        player: PlayerSpec,
        target: AttackTarget,
    },
    /// CR 702.61: you may exile a card from your hand that matches
    /// `filter`, linked to the source of the ability.
    Imprint {
        filter: LibraryFilter,
    },
    /// Internal: the card to exile for imprint.
    ImprintChoose {
        filter: LibraryFilter,
        source_id: ObjectId,
    },
    /// Internal: exile the chosen card and link it to the source.
    ImprintChosen {
        card_id: ObjectId,
        source_id: ObjectId,
    },
    /// CR 702.61: return the card exiled with the source to its owner's
    /// hand.
    ReturnImprinted,
    /// Internal: amass onto the chosen Army.
    AmassChosen {
        army_id: ObjectId,
        subtype: String,
        count: Value,
    },

    /// Rules text for an effect that has no game action in this engine.
    Described {
        text: String,
    },

    /// A card that the other nodes cannot describe.
    Custom {
        name: String,
    },

    Extended(Box<ExtendedEffect>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Constant(u32),
    /// CR 107.3: the value chosen for X as the spell was cast.
    #[serde(rename = "XValue")]
    X,
    /// The number of objects or players that the selector matches.
    Count(Selector),
    Extended(ExtendedValue),
}

/// The objects or players that an effect applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetSpec {
    /// CR 115.1: the target with this index, chosen as the spell or ability
    /// went on the stack.
    Chosen {
        index: usize,
        valid_kinds: Vec<TargetKind>,
    },
    Each(Selector),
    /// The spell itself, or the object that an ability came from.
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetKind {
    Player,
    Creature,
    Planeswalker,
    /// CR 310: a battle, which "any target" includes (CR 115.4).
    Battle,
    Artifact,
    Enchantment,
    Land,
    Permanent,
    Spell,
    Extended(ExtendedTargetKind),
}

/// CR 115.4: "any target" is a creature, a player, a planeswalker, or a
/// battle.
pub const ANY_TARGET: [TargetKind; 4] = [
    TargetKind::Player,
    TargetKind::Creature,
    TargetKind::Planeswalker,
    TargetKind::Battle,
];

/// The players that an effect applies to, relative to its controller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerSpec {
    Controller,
    /// Each opponent of the controller.
    Opponent,
    /// CR 115.1: the player chosen as the target with this index.
    TargetPlayer(usize),
    Each,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selector {
    Creatures {
        controller: ControllerFilter,
        filters: Vec<Filter>,
    },
    Permanents {
        controller: ControllerFilter,
        filters: Vec<Filter>,
    },
    Players {
        filters: Vec<Filter>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControllerFilter {
    You,
    Opponent,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Filter {
    HasColor(Color),
    HasType(String),
    HasSubtype(String),
    PowerLessOrEqual(i32),
    PowerGreaterOrEqual(i32),
    ToughnessLessOrEqual(i32),
    ManaValueLessOrEqual(u32),
    ManaValueEqual(u32),
    /// The object's mana value is no greater than the number of cards in
    /// its controller's graveyard.
    ManaValueAtMostControllerGraveyard,
    Extended(ExtendedFilter),
}

/// A fact about the game, from the point of view of one player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Condition {
    ControlPermanent(Selector),
    LifeAtOrBelow(u32),
    LifeAtOrAbove(u32),
    OpponentControlsPermanent(Selector),
    /// True when every selector matches at least one permanent.
    ControlsAll(Vec<Selector>),
    /// True when the source of the ability has an imprinted card.
    SourceHasImprint,
    StackIsEmpty,
    Extended(ExtendedCondition),
}

/// The cards a library search may find. Empty fields match every card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryFilter {
    /// The card must have at least one of these types.
    pub card_types: Vec<CardType>,
    /// The card must not have any of these types.
    pub not_card_types: Vec<CardType>,
    /// The card must have at least one of these subtypes.
    pub any_subtypes: Vec<String>,
    /// The card must have every one of these subtypes.
    pub all_subtypes: Vec<String>,
    /// The card must have at least one of these colors.
    pub colors: Vec<Color>,
    /// The card must have no colors.
    pub colorless: bool,
    pub mana_value_at_most: Option<u32>,
    pub mana_value_at_least: Option<u32>,
    pub name: Option<String>,
    /// The card's mana cost must be one of these, such as "mana cost {0}
    /// or {1}". A card with no mana cost matches none.
    #[serde(default)]
    pub mana_cost_in: Vec<ManaCost>,
    /// CR 205.4: the card must have the basic supertype, such as "basic
    /// land card".
    #[serde(default, skip_serializing_if = "is_false")]
    pub basic: bool,
    /// The card must have none of these subtypes, such as "non-Avatar".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_subtypes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub or_keywords: Vec<Keyword>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl LibraryFilter {
    pub fn matches(&self, card: &CardDefinition) -> bool {
        let has_required_type = (self.card_types.is_empty() && self.or_keywords.is_empty())
            || self
                .card_types
                .iter()
                .any(|card_type| card.card_types.contains(card_type))
            || self
                .or_keywords
                .iter()
                .any(|keyword| card.keywords.contains_key(keyword));
        let has_excluded_type = self
            .not_card_types
            .iter()
            .any(|card_type| card.card_types.contains(card_type));
        let has_required_subtype = self.any_subtypes.is_empty()
            || self
                .any_subtypes
                .iter()
                .any(|subtype| card.subtypes.contains(subtype));
        let has_all_subtypes = self
            .all_subtypes
            .iter()
            .all(|subtype| card.subtypes.contains(subtype));
        let has_excluded_subtype = self
            .not_subtypes
            .iter()
            .any(|subtype| card.subtypes.contains(subtype));
        let has_color =
            self.colors.is_empty() || self.colors.iter().any(|color| card.colors.contains(color));
        // CR 202.3: a card with no mana cost has mana value 0.
        let mana_value = card.mana_cost.as_ref().map_or(0, |cost| cost.mana_value());
        let within_max = self.mana_value_at_most.is_none_or(|max| mana_value <= max);
        let within_min = self.mana_value_at_least.is_none_or(|min| mana_value >= min);
        let has_name = self
            .name
            .as_ref()
            .is_none_or(|name| card.name.eq_ignore_ascii_case(name));
        let has_listed_cost = self.mana_cost_in.is_empty()
            || card.mana_cost.as_ref().is_some_and(|cost| {
                self.mana_cost_in
                    .iter()
                    .any(|listed| listed.same_symbols(cost))
            });
        let has_supertypes = !self.basic || card.supertypes.contains(&Supertype::Basic);
        has_required_type
            && has_supertypes
            && !has_excluded_type
            && has_required_subtype
            && has_all_subtypes
            && !has_excluded_subtype
            && has_color
            && (!self.colorless || card.colors.is_empty())
            && within_max
            && within_min
            && has_name
            && has_listed_cost
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchState {
    pub player: PlayerSpec,
    pub filter: LibraryFilter,
    pub destination: ZoneType,
    pub remaining: u32,
    pub reveal: bool,
    pub tapped: bool,
    pub shuffle: bool,
    pub found: Vec<ObjectId>,
    /// Ugin's -11: each card placed in exile may be cast without paying
    /// its mana cost this turn.
    #[serde(default)]
    pub may_cast_free: bool,
    /// CR 614.1c: a card put onto the battlefield enters with one counter
    /// of this kind, such as Neoform's "+1/+1 counter".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enters_with: Option<CounterType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LookKind {
    Scry,
    Surveil,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookState {
    pub kind: LookKind,
    pub player: PlayerSpec,
    pub looked_at: Vec<ObjectId>,
    pub index: usize,
    /// Cards chosen for the bottom of the library, or the graveyard when
    /// the kind is surveil.
    pub bottom: Vec<ObjectId>,
    /// Cards that stay on top, still to be ordered.
    pub top: Vec<ObjectId>,
    /// The top cards in the order the player chose, top card first.
    pub ordered_top: Vec<ObjectId>,
    /// The bottom cards in the order the player chose, top card first.
    pub ordered_bottom: Vec<ObjectId>,
    pub bottom_ordered: bool,
    pub top_ordered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TokenSource {
    Defined(Box<TokenDefinition>),
    /// A predefined token from the token table, by name.
    Named(String),
    /// CR 707.2
    CopyOf(TargetSpec),
}

/// CR 111.3: the characteristics of a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenDefinition {
    pub name: String,
    pub card_types: Vec<CardType>,
    pub subtypes: Vec<String>,
    pub colors: Vec<Color>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    #[serde(with = "map_as_pairs")]
    pub keywords: BTreeMap<Keyword, u32>,
    pub abilities: Abilities,
}

#[cfg(test)]
mod tests_library_filter_basic;
#[cfg(test)]
mod tests_reanimator;
#[cfg(test)]
mod tests_targets;
#[cfg(test)]
mod tests_value_serde;
