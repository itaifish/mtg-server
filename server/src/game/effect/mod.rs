use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ability::Abilities;
use super::card::CardType;
use super::counter::CounterType;
use super::keyword::Keyword;
use super::mana::{Color, ManaType};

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
    StackIsEmpty,
    Extended(ExtendedCondition),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TokenSource {
    Defined(TokenDefinition),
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
        | Effect::GainEnergy { player, .. } => visit_player_spec(player, visit),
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
        Effect::Custom { .. } => {}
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
