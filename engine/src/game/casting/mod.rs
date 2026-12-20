use serde::{Deserialize, Serialize};

use crate::game::ability::AbilityCost;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::extended::{bind_x, shift_target_indices};
use crate::game::effect::{
    target_requirements, ControllerFilter, Effect, Filter, Selector, TargetKind, Value,
};
use crate::game::mana::{Color, ManaCost, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::text::{number_word, with_article};
use crate::game::zone::ZoneType;

mod cast_zone;

pub use cast_zone::CastZone;

const LABEL_SEPARATOR: &str = " ";
const CLAUSE_SEPARATOR: &str = ", ";
const NO_MANA_SEPARATOR: &str = ": ";
const COLLECT_EVIDENCE: &str = "Collect evidence";
const COLOR_SEPARATOR: &str = " or ";
const DISCARD_ONE: &str = "Discard a card";
const DISCARD_LAND: &str = "Discard a land card";
const RETRACE: &str = "Retrace";
const RETRACE_DISCARDS: u32 = 1;
const EXILE_ANY_FROM_HAND: &str = "Exile any number of cards from your hand for a lower cost";
const PAY_LIFE_X: &str = "Pay X life";
const ONE: u32 = 1;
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
    /// CR 702.66a: the caster may exile cards from their graveyard, each
    /// of which pays for {1} of the total cost.
    #[serde(default, skip_serializing_if = "is_false")]
    pub delve: bool,
    /// CR 702.51a: the caster may tap untapped creatures, each of which
    /// pays for {1} or one mana of that creature's color.
    #[serde(default, skip_serializing_if = "is_false")]
    pub convoke: bool,
    /// CR 702.103a: the card has a bestow ability.
    #[serde(default)]
    pub bestow: bool,
    /// CR 702.153a: the card has casualty X.
    #[serde(default)]
    pub casualty: bool,
    /// CR 103.6a: the card may begin the game on the battlefield.
    #[serde(default)]
    pub opening_hand_battlefield: bool,
    /// CR 103.6a, Gemstone Caverns: only a player who is not the starting
    /// player may begin the game with the card on the battlefield. It
    /// enters with a luck counter, and the player exiles a card from their
    /// hand.
    #[serde(default, skip_serializing_if = "is_false")]
    pub opening_hand_luck: bool,
    /// CR 702.56a: an additional cost the caster may pay any number of
    /// times. The spell is copied once for each payment.
    pub replicate: Option<ManaCost>,
    /// CR 101.2: "This spell can't be countered."
    #[serde(default, skip_serializing_if = "is_false")]
    pub cant_be_countered: bool,
    /// "This spell costs {N} less to cast if it targets ...".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_reduction: Option<TargetReduction>,
    /// The rules text chooses an X even though the mana cost has no {X},
    /// such as Toxic Deluge's "pay X life".
    #[serde(default, skip_serializing_if = "is_false")]
    pub announces_x: bool,
    /// CR 602.2b: "This ability costs {1} less to activate for each ...",
    /// for the abilities of the card that function in its owner's hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_ability_reduction: Option<Value>,
    /// CR 702.47a: "Splice onto [subtype] [cost]".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splice: Option<Splice>,
}

/// CR 702.47a: as its owner casts a spell with `onto_subtype`, the card may
/// be revealed from their hand and `cost` paid as an additional cost. The
/// spell then also has the card's effect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Splice {
    pub onto_subtype: String,
    pub cost: ManaCost,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// CR 601.2f: a cost reduction that depends on what the spell targets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetReduction {
    /// The generic mana the spell costs less.
    pub amount: u32,
    /// What one of the targets must match.
    pub filters: Vec<Filter>,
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
    #[serde(flatten)]
    pub cast_from: CastZone,
    pub components: Vec<CostComponent>,
    /// A pitch cost without "If it's not your turn", such as Allosaurus
    /// Rider's.
    #[serde(default, skip_serializing_if = "is_false")]
    pub any_turn: bool,
    /// "If it's your turn, you may [cost] rather than pay this spell's mana
    /// cost", such as Mine Collapse's.
    #[serde(default, skip_serializing_if = "is_false")]
    pub your_turn_only: bool,
}

impl AlternativeCost {
    /// CR 702.109a
    pub fn dash(mana: ManaCost) -> Self {
        Self::from_any_zone(AlternativeCostKind::Dash, mana)
    }

    /// CR 702.74a
    pub fn evoke(mana: ManaCost) -> Self {
        Self::from_any_zone(AlternativeCostKind::Evoke, mana)
    }

    /// CR 702.74a: evoke whose cost is a card with one of `colors` exiled
    /// from the caster's hand.
    pub fn evoke_by_exiling(colors: Vec<Color>) -> Self {
        Self {
            kind: AlternativeCostKind::Evoke,
            mana: ManaCost { symbols: vec![] },
            cast_from: CastZone::Any,
            components: vec![CostComponent::ExileFromHand { colors }],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 118.9: an alternative cost that exiles a card with one of
    /// `colors` from the caster's hand.
    pub fn pitch(colors: Vec<Color>) -> Self {
        Self {
            kind: AlternativeCostKind::Pitch,
            mana: ManaCost { symbols: vec![] },
            cast_from: CastZone::Any,
            components: vec![CostComponent::ExileFromHand { colors }],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 118.9: "You may exile `count` [color] cards from your hand rather
    /// than pay this spell's mana cost", on any turn.
    pub fn pitch_any_turn(colors: Vec<Color>, count: usize) -> Self {
        Self {
            components: vec![CostComponent::ExileFromHand { colors }; count],
            any_turn: true,
            ..Self::pitch(vec![])
        }
    }

    /// CR 702.185a
    pub fn warp(mana: ManaCost) -> Self {
        Self::from_hand(AlternativeCostKind::Warp, mana)
    }

    /// CR 702.176a: the permanent enters with time counters and isn't a
    /// creature until the last is removed. The card's abilities say so.
    pub fn impending(mana: ManaCost) -> Self {
        Self::from_any_zone(AlternativeCostKind::Impending, mana)
    }

    /// CR 702.137a
    pub fn spectacle(mana: ManaCost) -> Self {
        Self::from_any_zone(AlternativeCostKind::Spectacle, mana)
    }

    /// CR 702.138a: cast from the graveyard for `mana` and by exiling
    /// `exiled_cards` other cards from that graveyard.
    pub fn escape(mana: ManaCost, exiled_cards: u32) -> Self {
        Self {
            kind: AlternativeCostKind::Escape,
            mana,
            cast_from: CastZone::Only(ZoneType::Graveyard),
            components: vec![CostComponent::ExileOtherCardsFromGraveyard(exiled_cards)],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 702.103a: bestow casts the card for `mana` and by collecting
    /// evidence, with the zone the card is cast from.
    pub fn bestow(mana: ManaCost, from_zone: ZoneType, evidence: u32) -> Self {
        Self {
            kind: AlternativeCostKind::Bestow,
            mana,
            cast_from: CastZone::Only(from_zone),
            components: vec![CostComponent::CollectEvidence(evidence)],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 702.138a: escape that exiles any number of other cards with at
    /// least `card_types` card types among them.
    pub fn escape_with_card_types(mana: ManaCost, card_types: u32) -> Self {
        Self {
            kind: AlternativeCostKind::Escape,
            mana,
            cast_from: CastZone::Only(ZoneType::Graveyard),
            components: vec![CostComponent::ExileOtherCardsWithCardTypes(card_types)],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 702.34a: cast from the graveyard by sacrificing `count`
    /// permanents that pass every filter, with no mana.
    pub fn flashback_by_sacrificing(count: u32, filters: Vec<Filter>) -> Self {
        Self {
            kind: AlternativeCostKind::Flashback,
            mana: ManaCost { symbols: vec![] },
            cast_from: CastZone::Only(ZoneType::Graveyard),
            components: vec![CostComponent::Sacrifice { count, filters }],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 118.9: "You may sacrifice `count` artifacts rather than pay this
    /// spell's mana cost."
    pub fn sacrifice(count: u32, filters: Vec<Filter>) -> Self {
        Self {
            kind: AlternativeCostKind::Sacrifice,
            mana: ManaCost { symbols: vec![] },
            cast_from: CastZone::Any,
            components: vec![CostComponent::Sacrifice { count, filters }],
            any_turn: false,
            your_turn_only: false,
        }
    }

    /// CR 118.9: "If it's your turn, you may sacrifice `count` [filters]
    /// rather than pay this spell's mana cost."
    pub fn sacrifice_on_your_turn(count: u32, filters: Vec<Filter>) -> Self {
        Self {
            your_turn_only: true,
            ..Self::sacrifice(count, filters)
        }
    }

    /// CR 118.9: the cost as the card's rules text states it, such as
    /// "Escape {3}{B}{B}, Exile five other cards from your graveyard".
    pub fn text(&self) -> String {
        let clauses = component_clauses(&self.components).join(CLAUSE_SEPARATOR);
        let mut head: Vec<String> = self
            .kind
            .keyword()
            .map(str::to_string)
            .into_iter()
            .collect();
        if !self.mana.symbols.is_empty() {
            head.push(self.mana.to_string());
        }
        let head = head.join(LABEL_SEPARATOR);
        match (head.is_empty(), clauses.is_empty()) {
            (true, _) => clauses,
            (false, true) => head,
            (false, false) if self.mana.symbols.is_empty() => {
                format!("{head}{NO_MANA_SEPARATOR}{clauses}")
            }
            (false, false) => format!("{head}{CLAUSE_SEPARATOR}{clauses}"),
        }
    }

    /// The parts of the cost that are not mana, such as "Exile a white
    /// card from your hand". `None` when the cost is only mana.
    pub fn components_text(&self) -> Option<String> {
        let clauses = component_clauses(&self.components);
        (!clauses.is_empty()).then(|| clauses.join(CLAUSE_SEPARATOR))
    }

    fn from_hand(kind: AlternativeCostKind, mana: ManaCost) -> Self {
        Self {
            cast_from: CastZone::Only(ZoneType::Hand),
            ..Self::from_any_zone(kind, mana)
        }
    }

    fn from_any_zone(kind: AlternativeCostKind, mana: ManaCost) -> Self {
        Self {
            kind,
            mana,
            cast_from: CastZone::Any,
            components: vec![],
            any_turn: false,
            your_turn_only: false,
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
    /// CR 702.103
    Bestow,
    /// CR 702.34
    Flashback,
    /// CR 702.176
    Impending,
    /// CR 702.66b: delve is not an alternative cost, so no card lists
    /// this kind. A game saved by a build that listed delve costs names
    /// it, and that game still loads.
    Delve,
    /// CR 118.9: a card exiled from hand.
    Pitch,
    /// CR 702.137a: a cost that can be paid if an opponent lost life this
    /// turn.
    Spectacle,
}

impl AlternativeCostKind {
    pub fn keyword(self) -> Option<&'static str> {
        match self {
            Self::Sacrifice | Self::Pitch => None,
            other => Some(other.label()),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dash => "Dash",
            Self::Escape => "Escape",
            Self::Evoke => "Evoke",
            Self::Warp => "Warp",
            Self::Sacrifice => "Sacrifice",
            Self::Bestow => "Bestow",
            Self::Flashback => "Flashback",
            Self::Impending => "Impending",
            Self::Delve => "Delve",
            Self::Pitch => "Pitch",
            Self::Spectacle => "Spectacle",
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
    /// CR 702.81a: "discarding a land card as an additional cost".
    pub fn retrace() -> Self {
        Self {
            label: RETRACE.into(),
            optional: false,
            mana: None,
            components: vec![CostComponent::DiscardLand(RETRACE_DISCARDS)],
        }
    }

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
    /// CR 119.4: pay life equal to the announced X.
    PayLifeX,
    /// CR 702.138a
    ExileOtherCardsFromGraveyard(u32),
    /// CR 701.21a: sacrifice `count` permanents that pass every filter,
    /// chosen as the cost is paid.
    Sacrifice { count: u32, filters: Vec<Filter> },
    /// CR 702.138a: exile any number of other cards from your graveyard
    /// with at least this many card types among them.
    ExileOtherCardsWithCardTypes(u32),
    /// CR 701.59a: collect evidence N. Exile any number of cards from your
    /// graveyard with total mana value N or greater.
    CollectEvidence(u32),
    /// "Exile a [color] card from your hand": one other card with one of
    /// `colors`, chosen as the cost is paid.
    ExileFromHand { colors: Vec<Color> },
    /// CR 701.9a: discard this many other cards, chosen as the cost is
    /// paid.
    Discard(u32),
    /// CR 702.81a: discard this many land cards, such as retrace's.
    DiscardLand(u32),
    /// CR 601.2f: "exile any number of [color] cards from your hand. This
    /// spell costs {`generic_each`} less to cast for each card exiled this
    /// way."
    ExileAnyNumberFromHand {
        colors: Vec<Color>,
        generic_each: u32,
    },
}

impl CostComponent {
    fn clause(&self, count: u32) -> String {
        match self {
            Self::Sacrifice { count: each, filters } => AbilityCost::Sacrifice {
                count: each * count,
                filters: filters.clone(),
            }
            .text(),
            Self::CollectEvidence(amount) => format!("{COLLECT_EVIDENCE} {amount}"),
            Self::ExileFromHand { colors } => {
                let colors: Vec<String> = colors
                    .iter()
                    .map(|color| format!("{color:?}").to_lowercase())
                    .collect();
                let colors = colors.join(COLOR_SEPARATOR);
                if count == ONE {
                    format!("Exile {} card from your hand", with_article(&colors))
                } else {
                    format!("Exile {} {colors} cards from your hand", number_word(count))
                }
            }
            Self::Discard(each) => match each * count {
                ONE => DISCARD_ONE.into(),
                total => format!("Discard {} cards", number_word(total)),
            },
            Self::DiscardLand(each) => match each * count {
                ONE => DISCARD_LAND.into(),
                total => format!("Discard {} land cards", number_word(total)),
            },
            Self::ExileAnyNumberFromHand { .. } => EXILE_ANY_FROM_HAND.into(),
            Self::PayLife(life) => format!("Pay {} life", life * count),
            Self::PayLifeX => PAY_LIFE_X.into(),
            Self::ExileOtherCardsFromGraveyard(cards) => format!(
                "Exile {} other cards from your graveyard",
                number_word(cards * count)
            ),
            Self::ExileOtherCardsWithCardTypes(types) => format!(
                "Exile any number of other cards from your graveyard with {} or more card types among them",
                number_word(*types)
            ),
        }
    }

    /// CR 702.138a, 701.59a: what the cards a cost exiles from the
    /// graveyard must add up to, if the cost exiles any.
    pub fn exile_requirement(&self) -> Option<ExileRequirement> {
        match self {
            Self::ExileOtherCardsFromGraveyard(count) => Some(ExileRequirement::Count(*count)),
            Self::ExileOtherCardsWithCardTypes(count) => Some(ExileRequirement::CardTypes(*count)),
            Self::CollectEvidence(amount) => Some(ExileRequirement::TotalManaValue(*amount)),
            Self::PayLife(_)
            | Self::PayLifeX
            | Self::Sacrifice { .. }
            | Self::ExileFromHand { .. }
            | Self::ExileAnyNumberFromHand { .. }
            | Self::Discard(_)
            | Self::DiscardLand(_) => None,
        }
    }
}

fn component_clauses(components: &[CostComponent]) -> Vec<String> {
    let mut runs: Vec<(&CostComponent, u32)> = vec![];
    for component in components {
        match runs.last_mut() {
            Some((last, count)) if *last == component => *count += 1,
            _ => runs.push((component, ONE)),
        }
    }
    runs.into_iter()
        .map(|(component, count)| component.clause(count))
        .collect()
}

/// What the cards exiled from a graveyard to pay a cost must add up to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExileRequirement {
    /// Exactly this many cards.
    Count(u32),
    /// Any number of cards with at least this many card types among them.
    CardTypes(u32),
    /// Any number of cards with at least this total mana value.
    TotalManaValue(u32),
    /// CR 702.66a: at most this many cards, one for each generic mana of
    /// the total cost.
    UpTo(u32),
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

impl Mode {
    /// A mode with one effect, such as an option of a choice of modes an
    /// ability makes as it resolves or goes on the stack (CR 700.2).
    pub fn fixed(label: String, effect: Effect) -> Self {
        Self {
            label,
            effect: ModeEffect::Fixed(effect),
        }
    }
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

/// CR 702.103a, 303.4a: a bestowed spell is an Aura spell that targets a
/// creature.
pub fn bestow_target_requirements() -> Vec<Vec<TargetKind>> {
    vec![vec![TargetKind::Creature]]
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
    /// The cards that a cost exiles from the graveyard or the hand.
    pub cost_objects: Option<Vec<ObjectId>>,
    /// CR 107.3a: read from the payment when there is one.
    pub x: Option<u32>,
    /// Targets collected by decisions, one list per chosen mode.
    pub mode_targets: Vec<Vec<SpellTarget>>,
    /// A decision was asked, so the cost is paid from the mana pool and the
    /// mana abilities the engine activates for the caster.
    pub asked: bool,
    /// CR 702.126a: the untapped artifacts tapped to pay for {1} each.
    #[serde(default)]
    pub improvise: Option<Vec<ObjectId>>,
    /// CR 702.51a: the untapped creatures tapped to pay for mana.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub convoke: Option<Vec<ObjectId>>,
    /// CR 702.56a: how many times the replicate cost is paid.
    #[serde(default)]
    pub replicate: Option<u32>,
    /// CR 701.21a: the permanents that a cost sacrifices.
    #[serde(default)]
    pub sacrificed: Option<Vec<ObjectId>>,
    /// CR 702.153a: the creature sacrificed for casualty.
    #[serde(default)]
    pub casualty: Option<ObjectId>,
    /// CR 702.153a: the caster declined casualty, or chose a creature.
    #[serde(default)]
    pub casualty_considered: bool,
    /// CR 608.2g: the spell is cast while a spell or ability resolves, so
    /// the caster needs no priority and the card type sets no timing.
    #[serde(default)]
    pub in_resolution: bool,
    /// CR 702.47a: the cards revealed from the hand to splice onto the
    /// spell, in the order their effects follow the spell's.
    #[serde(default)]
    pub spliced: Option<Vec<ObjectId>>,
    /// CR 702.137a: how the cast reads a spectacle cost. A request stored
    /// without this field replays as it was cast, with the cost reduction.
    #[serde(default = "SpectacleRule::of_stored_request")]
    pub spectacle: SpectacleRule,
}

/// How a cast reads the spectacle cost of a card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpectacleRule {
    /// CR 702.137a, 118.9: an alternative cost, which is one of the ways
    /// to cast the card while an opponent has lost life this turn.
    #[default]
    AlternativeCost,
    /// The mana cost is lower by the mana the spectacle cost saves, for
    /// each opponent who lost life this turn, and the card has no
    /// spectacle way. Earlier builds cast the card like this from every
    /// zone, such as from exile with Ragavan, Nimble Pilferer.
    CostReduction,
}

impl SpectacleRule {
    fn of_stored_request() -> Self {
        Self::CostReduction
    }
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
    /// CR 702.51a
    Convoke,
    Replicate,
    Sacrifice,
    Casualty,
    /// CR 702.47a
    Splice,
    /// CR 601.2c: the next target that a spliced card adds.
    SpliceTargets,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cast_zone;
#[cfg(test)]
mod tests_hand_exile;
#[cfg(test)]
mod tests_text;
#[cfg(test)]
mod tests_text_registry;
