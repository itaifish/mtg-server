use serde::{Deserialize, Serialize};

use crate::game::card::{CardInstance, CardType};
use crate::game::counter::CounterType;
use crate::game::state::GameState;

use super::{RuleAbility, RuleEffectKind};

/// The named counter that records the number chosen for a permanent.
pub(crate) const CHOSEN_NUMBER_COUNTER_PREFIX: &str = "chosen-number:";
pub(crate) const SPELL_MANA_VALUE_FORBIDDEN: &str =
    "an effect says spells with that mana value can't be cast";
pub(crate) const SPELL_WITH_X_FORBIDDEN: &str =
    "an effect says noncreature spells with {X} in their mana costs can't be cast";

/// The named counter that records the number chosen for a permanent.
pub fn chosen_number_counter(number: u32) -> CounterType {
    CounterType::Named(format!("{CHOSEN_NUMBER_COUNTER_PREFIX}{number}"))
}

/// Rule-changing static abilities of the control decks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlRule {
    /// CR 307.5: "Each opponent can cast spells only any time they could
    /// cast a sorcery."
    OpponentsCastOnlyAsSorcery,
    /// CR 101.2, 121.2: "Each opponent can't draw more than N cards each
    /// turn."
    OpponentsDrawLimit(u32),
    /// CR 101.2: "Noncreature spells with mana value equal to the chosen
    /// number can't be cast."
    NoncreatureSpellsWithChosenManaValueCantBeCast,
    /// CR 101.2: "Noncreature spells with mana value N or greater can't
    /// be cast."
    NoncreatureSpellsWithManaValueAtLeastCantBeCast(u32),
    /// CR 101.2: "Noncreature spells with {X} in their mana costs can't be
    /// cast."
    NoncreatureSpellsWithXCantBeCast,
}

impl From<ControlRule> for RuleAbility {
    fn from(rule: ControlRule) -> Self {
        Self::Control(rule)
    }
}

fn chosen_number(card: &CardInstance) -> Option<u32> {
    card.counters
        .iter()
        .find_map(|entry| match &entry.counter_type {
            CounterType::Named(name) => name
                .strip_prefix(CHOSEN_NUMBER_COUNTER_PREFIX)
                .and_then(|number| number.parse().ok()),
            _ => None,
        })
}

impl GameState {
    fn control_rules(&self) -> impl Iterator<Item = (&CardInstance, ControlRule)> {
        self.rule_abilities()
            .into_iter()
            .filter_map(|(source_id, rule)| match rule {
                RuleAbility::Control(rule) => Some((self.objects.get(&source_id)?, rule)),
                _ => None,
            })
    }

    /// CR 307.5: an effect lets the player cast spells only when they could
    /// cast a sorcery.
    pub fn casts_only_as_sorcery(&self, player_id: &str) -> bool {
        self.control_rules().any(|(source, rule)| {
            rule == ControlRule::OpponentsCastOnlyAsSorcery && source.controller() != player_id
        })
    }

    /// CR 702.8a: an effect lets the player cast sorcery spells as though
    /// they had flash.
    pub fn may_cast_sorceries_as_flash(&self, player_id: &str) -> bool {
        self.rule_effects().any(|kind| {
            matches!(kind, RuleEffectKind::MayCastSorceriesAsFlash(player) if player == player_id)
        })
    }

    /// CR 101.2: the player has drawn as many cards this turn as an effect
    /// allows, so a draw does nothing (CR 121.2b).
    pub fn draw_limit_reached(&self, player_id: &str) -> bool {
        let drawn = self.turn_trackers.cards_drawn_this_turn_by(player_id);
        self.control_rules().any(|(source, rule)| {
            matches!(rule, ControlRule::OpponentsDrawLimit(limit)
                if source.controller() != player_id && drawn >= limit)
        })
    }

    /// CR 101.2, 601.2e: why a spell with these card types and this mana
    /// value can't be cast, or `None`.
    pub fn spell_mana_value_prohibition(
        &self,
        card_types: &[CardType],
        mana_value: u32,
    ) -> Option<&'static str> {
        if card_types.contains(&CardType::Creature) {
            return None;
        }
        self.control_rules()
            .any(|(source, rule)| match rule {
                ControlRule::NoncreatureSpellsWithChosenManaValueCantBeCast => {
                    chosen_number(source) == Some(mana_value)
                }
                ControlRule::NoncreatureSpellsWithManaValueAtLeastCantBeCast(least) => {
                    mana_value >= least
                }
                _ => false,
            })
            .then_some(SPELL_MANA_VALUE_FORBIDDEN)
    }

    /// CR 101.2, 601.2e: why a spell with these card types and {X} in its
    /// mana cost can't be cast, or `None`.
    pub fn spell_with_x_prohibition(&self, card_types: &[CardType]) -> Option<&'static str> {
        if card_types.contains(&CardType::Creature) {
            return None;
        }
        self.control_rules()
            .any(|(_, rule)| rule == ControlRule::NoncreatureSpellsWithXCantBeCast)
            .then_some(SPELL_WITH_X_FORBIDDEN)
    }
}
