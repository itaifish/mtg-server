use std::collections::{BTreeMap, BTreeSet};

use crate::game::card::ObjectId;
use crate::game::casting::AlternativeCostKind;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{DecisionAnswer, GameState};

/// A way of playing a card that the soak wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Line {
    /// CR 702.109
    Dash,
    /// CR 702.138
    Escape,
    /// CR 702.74
    Evoke,
    /// CR 118.9: Salvage Titan's "sacrifice three artifacts".
    SacrificeCost,
    /// CR 702.34
    Flashback,
    /// CR 702.170a: a card was plotted from a hand.
    Plot,
    /// CR 702.170d: a plotted card was cast from exile.
    PlottedCast,
    /// CR 702.33
    Kicker,
    /// CR 709.3: one half of a split card.
    SplitHalf,
    /// CR 702.102: both halves of a split card.
    Fused,
    /// CR 606
    LoyaltyAbility,
    WishFromSideboard,
    WishFromExile,
    /// CR 103.6b
    OpeningHandReveal,
    /// A seat that swapped sideboard cards into its deck.
    SideboardedDeck,
    /// A seat whose deck holds the guest cards.
    GuestCards,
    /// CR 601.2b: an optional cost named in the cast action.
    AnnouncedCost,
    /// CR 601.2h: the same cast with the mana of each symbol named.
    AnnouncedCostNamedPayment,
}

const ALTERNATIVE_LINES: [(AlternativeCostKind, Line); 5] = [
    (AlternativeCostKind::Dash, Line::Dash),
    (AlternativeCostKind::Escape, Line::Escape),
    (AlternativeCostKind::Evoke, Line::Evoke),
    (AlternativeCostKind::Sacrifice, Line::SacrificeCost),
    (AlternativeCostKind::Flashback, Line::Flashback),
];

/// What one game used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Coverage {
    /// Cards cast as a spell or played as a land.
    pub(crate) played: BTreeSet<String>,
    /// Cards with an ability that was activated, mana abilities included.
    pub(crate) activated: BTreeSet<String>,
    /// Cards that Karn's wish put into a hand.
    pub(crate) wished: BTreeSet<String>,
    /// How many times each line was played.
    pub(crate) lines: BTreeMap<Line, u32>,
    /// The spells on the stack that are already counted.
    counted_spells: BTreeSet<ObjectId>,
    /// The cards that are plotted and were not cast since.
    plotted: BTreeSet<ObjectId>,
}

fn card_name(state: &GameState, object_id: ObjectId) -> Option<String> {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
}

/// The lines the spell `object_id` was cast with. `None` while its cast is
/// not finished.
fn cast_lines(state: &GameState, object_id: ObjectId) -> Option<Vec<Line>> {
    let record = state.cast_record(object_id)?;
    let casting = &state.objects.get(&object_id)?.definition.casting;
    let mut lines: Vec<Line> = ALTERNATIVE_LINES
        .iter()
        .filter(|(kind, _)| record.alternative == Some(*kind))
        .map(|(_, line)| *line)
        .collect();
    if record.was_kicked() {
        lines.push(Line::Kicker);
    }
    if !casting.mode_costs.is_empty() {
        let fused = casting
            .fused_mode
            .is_some_and(|mode| record.modes == [mode]);
        lines.push(if fused { Line::Fused } else { Line::SplitHalf });
    }
    Some(lines)
}

impl Coverage {
    pub(crate) fn count(&mut self, line: Line) {
        *self.lines.entry(line).or_default() += 1;
    }

    pub(crate) fn activated(&mut self, state: &GameState, object_id: ObjectId) {
        self.activated.extend(card_name(state, object_id));
    }

    /// Counts a plot when the ability that was activated plotted the card.
    pub(crate) fn observe_plot(&mut self, state: &GameState, object_id: ObjectId) {
        if state.is_plotted(object_id) && self.plotted.insert(object_id) {
            self.count(Line::Plot);
        }
    }

    /// Counts every spell that reached the stack since the last call.
    pub(crate) fn observe_stack(&mut self, state: &GameState) {
        let on_stack: BTreeSet<ObjectId> = state
            .stack
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                StackEntryKind::Spell { object_id } => Some(object_id),
                StackEntryKind::Ability { .. } => None,
            })
            .collect();
        self.counted_spells.retain(|id| on_stack.contains(id));
        for object_id in on_stack {
            if self.counted_spells.contains(&object_id) {
                continue;
            }
            let Some(lines) = cast_lines(state, object_id) else {
                continue;
            };
            self.counted_spells.insert(object_id);
            self.played.extend(card_name(state, object_id));
            if self.plotted.remove(&object_id) {
                self.count(Line::PlottedCast);
            }
            for line in lines {
                self.count(line);
            }
        }
    }

    /// Counts the cards that `answer` takes with Karn's wish. `before` is
    /// the game as the wish was asked.
    pub(crate) fn observe_wish(&mut self, before: &GameState, answer: &DecisionAnswer) {
        let DecisionAnswer::Objects(chosen) = answer else {
            return;
        };
        for target in chosen {
            let SpellTarget::Object(object_id) = target else {
                continue;
            };
            let line = if before.exile.contains(object_id) {
                Line::WishFromExile
            } else {
                Line::WishFromSideboard
            };
            self.count(line);
            self.wished.extend(card_name(before, *object_id));
        }
    }
}
