use serde::{Deserialize, Serialize};

use super::RuleAbility;
use crate::game::card::{CardType, ObjectId};
use crate::game::state::GameState;

/// Rules of the land ramp decks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RampRule {
    /// "Lands you control enter untapped." CR 616.1: when a land has an
    /// ability that says it enters tapped, its controller orders the two
    /// effects, and the engine applies this one last.
    LandsYouControlEnterUntapped,
    /// CR 502.3: "[Subtype]s don't untap during their controllers' untap
    /// steps."
    DontUntap { subtype: String },
}

impl GameState {
    fn ramp_rules(&self) -> impl Iterator<Item = (ObjectId, RampRule)> {
        self.rule_abilities()
            .into_iter()
            .filter_map(|(source_id, rule)| match rule {
                RuleAbility::Ramp(rule) => Some((source_id, rule)),
                _ => None,
            })
    }

    /// Whether a land that `controller` puts onto the battlefield enters
    /// untapped whatever else says.
    pub(crate) fn land_enters_untapped(&self, object_id: ObjectId, controller: &str) -> bool {
        let is_land = self
            .effective_card_as_entering(object_id)
            .is_some_and(|card| card.card_types.contains(&CardType::Land));
        is_land
            && self.ramp_rules().any(|(source_id, rule)| {
                rule == RampRule::LandsYouControlEnterUntapped
                    && self
                        .controller_of(source_id)
                        .is_some_and(|source_controller| source_controller == controller)
            })
    }

    /// CR 502.3: whether a rule keeps the permanent tapped in its
    /// controller's untap step.
    pub(crate) fn kept_from_untapping(&self, object_id: ObjectId) -> bool {
        let Some(card) = self.effective_card(object_id) else {
            return false;
        };
        self.ramp_rules().any(|(_, rule)| match rule {
            RampRule::DontUntap { subtype } => card.subtypes.contains(&subtype),
            RampRule::LandsYouControlEnterUntapped => false,
        })
    }
}
