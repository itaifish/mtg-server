use serde::{Deserialize, Serialize};

use crate::game::ability::AbilityCost;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::extended::{bind_x, shift_target_indices};
use crate::game::effect::{target_requirements, ControllerFilter, Effect, Filter, Selector, Value};
use crate::game::mana::{ManaCost, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::zone::ZoneType;

const TEXT_SEPARATOR: &str = " ";
const SACRIFICE_PREFIX: &str = "Sacrifice ";
pub const WRONG_TARGET_COUNT: &str = "the targets do not fit the chosen modes";
pub const AMBIGUOUS_TARGETS: &str =
    "two chosen modes take a variable number of targets, so the targets must be chosen per mode";

/// CR 601.2: what a card says about how it is cast, beyond its mana cost.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CastingRules {
    /// CR 118.9
    pub alternative_costs: Vec<AlternativeCost>,
    /// CR 118.8
    pub additional_costs: Vec<AdditionalCost>,
    /// CR 700.2
    pub modes: Option<Modes>,
    /// CR 709.3: the mana cost of each mode when a split card or a card
    /// with fused halves is cast. Empty when the modes do not change the
    /// cost.
    #[serde(default)]
    pub mode_costs: Vec<ManaCost>,
    /// CR 702.102a: the mode that casts both halves of a split card with
    /// fuse, which is allowed only from the hand.
    #[serde(default)]
    pub fused_mode: Option<u32>,
    /// "This spell costs {1} less to cast for each ...".
    pub generic_reduction: Option<Value>,
    /// "Cast this spell only ...".
    pub timing: Option<CastTiming>,
    /// CR 702.126a: the caster may tap untapped artifacts, each of which
    /// pays for {1}.
    pub improvise: bool,
    /// CR 702.56a: an additional cost the caster may pay any number of
    /// times. The spell is copied once for each payment.
    pub replicate: Option<ManaCost>,
}

impl CastingRules {
    /// CR 702.41a: "This spell costs {1} less to cast for each artifact you
    /// control."
    pub fn affinity_for_artifacts() -> Self {
        Self {
            generic_reduction: Some(Value::Count(Selector::Permanents {
                controller: ControllerFilter::You,
                filters: vec![Filter::Extended(ExtendedFilter::CardType(
                    CardType::Artifact,
                ))],
            })),
            ..Default::default()
        }
    }
}

/// CR 118.9: a cost paid in place of the mana cost.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlternativeCost {
    pub kind: AlternativeCostKind,
    pub mana: ManaCost,
    /// The zone the card is cast from for this cost.
    pub from_zone: ZoneType,
    pub components: Vec<CostComponent>,
}

impl AlternativeCost {
    /// CR 702.109a
    pub fn dash(mana: ManaCost) -> Self {
        Self::from_hand(AlternativeCostKind::Dash, mana)
    }

    /// CR 702.74a
    pub fn evoke(mana: ManaCost) -> Self {
        Self::from_hand(AlternativeCostKind::Evoke, mana)
    }

    /// CR 702.185a
    pub fn warp(mana: ManaCost) -> Self {
        Self::from_hand(AlternativeCostKind::Warp, mana)
    }

    /// CR 702.138a: cast from the graveyard for `mana` and by exiling
    /// `exiled_cards` other cards from that graveyard.
    pub fn escape(mana: ManaCost, exiled_cards: u32) -> Self {
        Self {
            kind: AlternativeCostKind::Escape,
            mana,
            from_zone: ZoneType::Graveyard,
            components: vec![CostComponent::ExileOtherCardsFromGraveyard(exiled_cards)],
        }
    }

    /// CR 118.9: "You may sacrifice `count` artifacts rather than pay this
    /// spell's mana cost."
    pub fn sacrifice(count: u32, filters: Vec<Filter>) -> Self {
        Self {
            kind: AlternativeCostKind::Sacrifice,
            mana: ManaCost { symbols: vec![] },
            from_zone: ZoneType::Hand,
            components: vec![CostComponent::Sacrifice { count, filters }],
        }
    }

    /// The cost as a player reads it, for example "Dash {1}{R}" or
    /// "Sacrifice 3 artifacts".
    pub fn text(&self) -> String {
        let mut parts = vec![self.kind.label().to_string()];
        if !self.mana.symbols.is_empty() {
            parts.push(self.mana.to_string());
        }
        parts.extend(self.components.iter().filter_map(CostComponent::detail));
        parts.join(TEXT_SEPARATOR)
    }

    fn from_hand(kind: AlternativeCostKind, mana: ManaCost) -> Self {
        Self {
            kind,
            mana,
            from_zone: ZoneType::Hand,
            components: vec![],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlternativeCostKind {
    /// CR 702.109
    Dash,
    /// CR 702.138
    Escape,
    /// CR 702.74
    Evoke,
    /// CR 702.185
    Warp,
    /// CR 118.9: a cost of sacrificed permanents with no keyword.
    Sacrifice,
}

impl AlternativeCostKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dash => "Dash",
            Self::Escape => "Escape",
            Self::Evoke => "Evoke",
            Self::Warp => "Warp",
            Self::Sacrifice => "Sacrifice",
        }
    }
}

/// CR 118.8: a cost paid on top of the mana cost or the alternative cost.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdditionalCost {
    pub label: String,
    /// CR 702.33a: an optional additional cost, such as kicker.
    pub optional: bool,
    pub mana: Option<ManaCost>,
    pub components: Vec<CostComponent>,
}

impl AdditionalCost {
    /// CR 702.33a
    pub fn kicker(mana: ManaCost) -> Self {
        Self {
            label: "Kicker".into(),
            optional: true,
            mana: Some(mana),
            components: vec![],
        }
    }
}

/// A part of a cost that is not mana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostComponent {
    /// CR 119.4
    PayLife(u32),
    /// CR 702.138a
    ExileOtherCardsFromGraveyard(u32),
    /// CR 701.21a: sacrifice `count` permanents that pass every filter,
    /// chosen as the cost is paid.
    Sacrifice { count: u32, filters: Vec<Filter> },
}

impl CostComponent {
    /// What a sacrifice cost takes, such as "3 artifacts". The other
    /// components are named by the label of their alternative cost.
    fn detail(&self) -> Option<String> {
        match self {
            Self::Sacrifice { count, filters } => {
                let text = AbilityCost::Sacrifice {
                    count: *count,
                    filters: filters.clone(),
                }
                .text();
                text.strip_prefix(SACRIFICE_PREFIX).map(str::to_string)
            }
            Self::PayLife(_) | Self::ExileOtherCardsFromGraveyard(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastTiming {
    /// "Cast this spell only during your turn."
    YourTurn,
    /// "Cast this spell only during an opponent's turn."
    OpponentsTurn,
    /// "Cast this spell only during combat."
    Combat,
}

/// CR 700.2: "Choose one", "Choose two", and so on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Modes {
    pub min: u32,
    pub max: u32,
    pub options: Vec<Mode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mode {
    pub label: String,
    pub effect: ModeEffect,
}

/// The effect of one mode. Its target indexes start at zero.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ModeEffect {
    Fixed(Effect),
    /// CR 115.1b: "any number of target" or "up to N target". `effect`
    /// names target zero and applies once to each target.
    PerTarget {
        limit: TargetLimit,
        effect: Effect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TargetLimit {
    UpTo(u32),
    UpToX,
    Any,
}

impl TargetLimit {
    pub fn max(self, x: u32) -> u32 {
        match self {
            Self::UpTo(max) => max,
            Self::UpToX => x,
            Self::Any => u32::MAX,
        }
    }
}

impl ModeEffect {
    /// The number of targets the mode takes, or `None` if the player
    /// chooses how many.
    pub fn fixed_target_count(&self) -> Option<usize> {
        match self {
            Self::Fixed(effect) => Some(target_requirements(effect).len()),
            Self::PerTarget { .. } => None,
        }
    }

    /// The effect of the mode for `target_count` targets, with its target
    /// indexes starting at `offset`.
    fn with_targets(&self, target_count: usize, offset: usize) -> Effect {
        match self {
            Self::Fixed(effect) => {
                let mut effect = effect.clone();
                shift_target_indices(&mut effect, offset);
                effect
            }
            Self::PerTarget { effect, .. } => Effect::Sequence(
                (0..target_count)
                    .map(|position| {
                        let mut effect = effect.clone();
                        shift_target_indices(&mut effect, offset + position);
                        effect
                    })
                    .collect(),
            ),
        }
    }
}

impl CastingRules {
    /// CR 709.3: the mana cost of a split card cast with the chosen modes.
    /// `None` when the modes do not change the cost.
    pub fn mode_cost(&self, chosen: &[u32]) -> Option<ManaCost> {
        if self.mode_costs.is_empty() {
            return None;
        }
        let mut cost = ManaCost { symbols: vec![] };
        for index in chosen {
            let part = self.mode_costs.get(*index as usize)?;
            cost.symbols.extend(part.symbols.iter().copied());
        }
        Some(cost)
    }
}

impl Modes {
    /// CR 700.2a: the chosen modes in the order they are printed.
    pub fn in_printed_order(chosen: &[u32]) -> Vec<u32> {
        let mut ordered = chosen.to_vec();
        ordered.sort_unstable();
        ordered
    }

    /// Splits one list of targets between the chosen modes, in printed
    /// order. At most one of them may take a variable number.
    pub fn split_targets(
        &self,
        chosen: &[u32],
        targets: &[SpellTarget],
    ) -> Result<Vec<Vec<SpellTarget>>, &'static str> {
        let counts: Vec<Option<usize>> = chosen
            .iter()
            .filter_map(|index| self.options.get(*index as usize))
            .map(|mode| mode.effect.fixed_target_count())
            .collect();
        let fixed: usize = counts.iter().flatten().sum();
        let variable_modes = counts.iter().filter(|count| count.is_none()).count();
        if variable_modes > 1 {
            return Err(AMBIGUOUS_TARGETS);
        }
        if targets.len() < fixed || (variable_modes == 0 && targets.len() != fixed) {
            return Err(WRONG_TARGET_COUNT);
        }
        let variable = targets.len() - fixed;

        let mut remaining = targets;
        let mut split = vec![];
        for count in counts {
            let (taken, rest) = remaining.split_at(count.unwrap_or(variable));
            split.push(taken.to_vec());
            remaining = rest;
        }
        Ok(split)
    }
}

/// CR 601.2b, 601.2c: the effect of a spell as it was cast, with the
/// chosen modes in printed order, one list of targets, and X written into
/// the target restrictions. `mode_targets` holds how many targets each
/// chosen mode got.
pub fn effect_as_cast(
    printed: Option<&Effect>,
    modes: Option<&Modes>,
    chosen: &[u32],
    mode_targets: &[usize],
    x: u32,
) -> Option<Effect> {
    let mut effect = match modes {
        None => printed?.clone(),
        Some(modes) => {
            let mut offset = 0;
            let mut effects = vec![];
            for (index, target_count) in chosen.iter().zip(mode_targets) {
                let mode = modes.options.get(*index as usize)?;
                effects.push(mode.effect.with_targets(*target_count, offset));
                offset += target_count;
            }
            Effect::Sequence(effects)
        }
    };
    bind_x(&mut effect, x);
    Some(effect)
}

/// CR 601.2b: how a spell is cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastWay {
    /// For the mana cost.
    Normal,
    /// For the alternative cost at this index of the card's list.
    Alternative(usize),
}

/// CR 601.2: the choices of a player who casts a spell. A choice that is
/// `None` has not been made. The engine asks for it with a decision when
/// the card gives more than one answer.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CastRequest {
    pub object_id: ObjectId,
    /// CR 601.2h: one payment per symbol of the total cost. `None` pays
    /// from the mana pool without a choice.
    pub payment: Option<Vec<SymbolPayment>>,
    /// CR 601.2c: for a modal spell, the targets of the chosen modes in
    /// printed order.
    pub targets: Option<Vec<SpellTarget>>,
    /// CR 601.2b
    pub modes: Option<Vec<u32>>,
    pub way: Option<CastWay>,
    /// Indexes of the optional additional costs that are paid.
    pub optional_costs: Option<Vec<u32>>,
    /// The cards that a cost exiles.
    pub cost_objects: Option<Vec<ObjectId>>,
    /// CR 107.3a: read from the payment when there is one.
    pub x: Option<u32>,
    /// Targets collected by decisions, one list per chosen mode.
    pub mode_targets: Vec<Vec<SpellTarget>>,
    /// A decision was asked, so the cost is paid from the mana pool.
    pub asked: bool,
    /// CR 702.126a: the untapped artifacts tapped to pay for {1} each.
    #[serde(default)]
    pub improvise: Option<Vec<ObjectId>>,
    /// CR 702.56a: how many times the replicate cost is paid.
    #[serde(default)]
    pub replicate: Option<u32>,
    /// CR 701.21a: the permanents that a cost sacrifices.
    #[serde(default)]
    pub sacrificed: Option<Vec<ObjectId>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastChoice {
    Way {
        ways: Vec<CastWay>,
    },
    Modes,
    /// CR 700.2a: the answer indexes `offered`, the modes the caster can
    /// choose.
    OfferedModes {
        offered: Vec<u32>,
    },
    OptionalCosts {
        indexes: Vec<u32>,
    },
    CostObjects,
    X,
    ModeTargets,
    Improvise,
    Replicate,
    Sacrifice,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_text;
