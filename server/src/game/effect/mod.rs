use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ability::{Abilities, Activation};
use super::card::{CardDefinition, CardType};
use super::counter::CounterType;
use super::keyword::Keyword;
use super::mana::{Color, ManaType};
use super::map_as_pairs;
use super::state::AttackTarget;
use super::zone::ZoneType;

pub mod extended;

use extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ExtendedValue,
};

const PLAYER_TARGET: [TargetKind; 1] = [TargetKind::Player];

/// One node of the tree that says what a spell or ability does.
#[derive(Debug, Clone, Serialize, Deserialize)]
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
        object_id: super::card::ObjectId,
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
        object_id: super::card::ObjectId,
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
        token_id: super::card::ObjectId,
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
        source_id: super::card::ObjectId,
    },
    /// Internal: exile the chosen card and link it to the source.
    ImprintChosen {
        card_id: super::card::ObjectId,
        source_id: super::card::ObjectId,
    },
    /// CR 702.61: return the card exiled with the source to its owner's
    /// hand.
    ReturnImprinted,
    /// Internal: amass onto the chosen Army.
    AmassChosen {
        army_id: super::card::ObjectId,
        subtype: String,
        count: Value,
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
    XValue,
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
    Artifact,
    Enchantment,
    Land,
    Permanent,
    Spell,
    Extended(ExtendedTargetKind),
}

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
}

impl LibraryFilter {
    pub fn matches(&self, card: &CardDefinition) -> bool {
        let has_required_type = self.card_types.is_empty()
            || self
                .card_types
                .iter()
                .any(|card_type| card.card_types.contains(card_type));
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
        has_required_type
            && !has_excluded_type
            && has_required_subtype
            && has_all_subtypes
            && has_color
            && (!self.colorless || card.colors.is_empty())
            && within_max
            && within_min
            && has_name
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
    pub found: Vec<super::card::ObjectId>,
    /// Ugin's -11: each card placed in exile may be cast without paying
    /// its mana cost this turn.
    #[serde(default)]
    pub may_cast_free: bool,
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
    pub looked_at: Vec<super::card::ObjectId>,
    pub index: usize,
    /// Cards chosen for the bottom of the library, or the graveyard when
    /// the kind is surveil.
    pub bottom: Vec<super::card::ObjectId>,
    /// Cards that stay on top, still to be ordered.
    pub top: Vec<super::card::ObjectId>,
    /// The top cards in the order the player chose, top card first.
    pub ordered_top: Vec<super::card::ObjectId>,
    /// The bottom cards in the order the player chose, top card first.
    pub ordered_bottom: Vec<super::card::ObjectId>,
    pub bottom_ordered: bool,
    pub top_ordered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TokenSource {
    Defined(TokenDefinition),
    /// A predefined token from the token table, by name.
    Named(String),
    /// CR 707.2
    CopyOf(TargetSpec),
}

/// CR 111.3: the characteristics of a token.
#[derive(Debug, Clone, Serialize, Deserialize)]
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

impl Effect {
    /// The name of the variant, for a message about this effect.
    pub fn name(&self) -> &'static str {
        match self {
            Self::DealDamage { .. } => "DealDamage",
            Self::GainLife { .. } => "GainLife",
            Self::LoseLife { .. } => "LoseLife",
            Self::DrawCards { .. } => "DrawCards",
            Self::Discard { .. } => "Discard",
            Self::Mill { .. } => "Mill",
            Self::AddMana { .. } => "AddMana",
            Self::Destroy { .. } => "Destroy",
            Self::Exile { .. } => "Exile",
            Self::Bounce { .. } => "Bounce",
            Self::Tap { .. } => "Tap",
            Self::Untap { .. } => "Untap",
            Self::AddCounters { .. } => "AddCounters",
            Self::RemoveCounters { .. } => "RemoveCounters",
            Self::ModifyPowerToughness { .. } => "ModifyPowerToughness",
            Self::Counter { .. } => "Counter",
            Self::Sequence(_) => "Sequence",
            Self::ForEach { .. } => "ForEach",
            Self::Conditional { .. } => "Conditional",
            Self::Choose { .. } => "Choose",
            Self::GainEnergy { .. } => "GainEnergy",
            Self::CreateToken { .. } => "CreateToken",
            Self::SearchLibrary { .. } => "SearchLibrary",
            Self::Scry { .. } => "Scry",
            Self::Surveil { .. } => "Surveil",
            Self::CreateTokenAttacking { .. } => "CreateTokenAttacking",
            Self::Amass { .. } => "Amass",
            Self::SearchStep(_) => "SearchStep",
            Self::LookStep(_) => "LookStep",
            Self::ActivateStep(_) => "ActivateStep",
            Self::ActivateChosen { .. } => "ActivateChosen",
            Self::SearchPlace { .. } => "SearchPlace",
            Self::FinishLook(_) => "FinishLook",
            Self::SetTapped { .. } => "SetTapped",
            Self::SetAttacking { .. } => "SetAttacking",
            Self::AddAttacker { .. } => "AddAttacker",
            Self::Imprint { .. } => "Imprint",
            Self::ImprintChoose { .. } => "ImprintChoose",
            Self::ImprintChosen { .. } => "ImprintChosen",
            Self::ReturnImprinted => "ReturnImprinted",
            Self::AmassChosen { .. } => "AmassChosen",
            Self::Custom { .. } => "Custom",
            Self::Extended(effect) => effect.name(),
        }
    }
}

/// CR 115.1: the kinds that are legal for each target of `effect`, by target
/// index. Empty if the effect has no targets. An index that no node names
/// has no legal kind.
pub fn target_requirements(effect: &Effect) -> Vec<Vec<TargetKind>> {
    let mut by_index: BTreeMap<usize, Vec<TargetKind>> = BTreeMap::new();
    for_each_target(effect, &mut |index, kinds| {
        by_index.entry(index).or_insert_with(|| kinds.to_vec());
    });
    let count = by_index.keys().next_back().map_or(0, |last| last + 1);
    (0..count)
        .map(|index| by_index.remove(&index).unwrap_or_default())
        .collect()
}

/// Calls `visit` with the index and the legal kinds of each target that a
/// node of `effect` names. Two nodes can name the same index.
fn for_each_target(effect: &Effect, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match effect {
        Effect::DealDamage { target, .. }
        | Effect::Destroy { target }
        | Effect::Exile { target }
        | Effect::Bounce { target }
        | Effect::Tap { target }
        | Effect::Untap { target }
        | Effect::Counter { target }
        | Effect::AddCounters { target, .. }
        | Effect::RemoveCounters { target, .. }
        | Effect::ModifyPowerToughness { target, .. } => visit_target_spec(target, visit),
        Effect::GainLife { player, .. }
        | Effect::LoseLife { player, .. }
        | Effect::DrawCards { player, .. }
        | Effect::Discard { player, .. }
        | Effect::Mill { player, .. }
        | Effect::AddMana { player, .. }
        | Effect::GainEnergy { player, .. }
        | Effect::Scry { player, .. }
        | Effect::Surveil { player, .. }
        | Effect::CreateTokenAttacking { player, .. }
        | Effect::Amass { player, .. } => visit_player_spec(player, visit),
        Effect::CreateToken { token, player, .. } => {
            if let TokenSource::CopyOf(target) = token {
                visit_target_spec(target, visit);
            }
            visit_player_spec(player, visit);
        }
        Effect::Sequence(effects)
        | Effect::Choose {
            options: effects, ..
        } => {
            for child in effects {
                for_each_target(child, visit);
            }
        }
        Effect::ForEach { effect, .. } => for_each_target(effect, visit),
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            for_each_target(then_effect, visit);
            if let Some(child) = else_effect {
                for_each_target(child, visit);
            }
        }
        Effect::SearchLibrary { .. }
        | Effect::SearchStep(_)
        | Effect::LookStep(_)
        | Effect::ActivateStep(_)
        | Effect::ActivateChosen { .. }
        | Effect::SearchPlace { .. }
        | Effect::FinishLook(_)
        | Effect::SetTapped { .. }
        | Effect::SetAttacking { .. }
        | Effect::AddAttacker { .. }
        | Effect::Imprint { .. }
        | Effect::ImprintChoose { .. }
        | Effect::ImprintChosen { .. }
        | Effect::ReturnImprinted
        | Effect::AmassChosen { .. }
        | Effect::Custom { .. } => {}
        Effect::Extended(effect) => extended::for_each_target(effect, visit),
    }
}

fn visit_target_spec(spec: &TargetSpec, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match spec {
        TargetSpec::Chosen { index, valid_kinds } => visit(*index, valid_kinds),
        TargetSpec::Each(_) | TargetSpec::Source => {}
    }
}

fn visit_player_spec(spec: &PlayerSpec, visit: &mut impl FnMut(usize, &[TargetKind])) {
    match spec {
        PlayerSpec::TargetPlayer(index) => visit(*index, &PLAYER_TARGET),
        PlayerSpec::Controller | PlayerSpec::Opponent | PlayerSpec::Each => {}
    }
}

#[cfg(test)]
mod tests_targets;
