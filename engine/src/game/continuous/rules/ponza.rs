use serde::{Deserialize, Serialize};

use crate::game::card::{CardType, ObjectId};
use crate::game::state::GameState;

use super::RuleAbility;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PonzaRule {
    /// CR 119.7, 119.8: "Your life total can't change."
    LifeTotalCantChange,
    /// CR 614.1a: "If a nontoken creature would enter and it wasn't cast,
    /// exile it instead."
    UncastCreaturesAreExiled,
    /// CR 101.2: "Your opponents can't cast spells from anywhere other
    /// than their hands."
    OpponentsCastOnlyFromHand,
    /// CR 101.2: "Spells you control can't be countered."
    YourSpellsCantBeCountered,
}

impl GameState {
    fn has_ponza_rule(&self, wanted: PonzaRule, controller: Option<&str>) -> bool {
        self.rule_abilities().iter().any(|(source_id, rule)| {
            matches!(rule, RuleAbility::Ponza(found) if *found == wanted)
                && controller.is_none_or(|controller| {
                    self.controller_of(*source_id)
                        .is_some_and(|source_controller| source_controller == controller)
                })
        })
    }

    /// CR 119.7, 119.8: the player can't gain life, lose life, or pay any
    /// amount of life except 0.
    pub fn life_total_cant_change(&self, player_id: &str) -> bool {
        self.has_ponza_rule(PonzaRule::LifeTotalCantChange, Some(player_id))
    }

    /// CR 101.2: a spell that `controller` controls can't be countered.
    pub(crate) fn spells_cant_be_countered(&self, controller: &str) -> bool {
        self.has_ponza_rule(PonzaRule::YourSpellsCantBeCountered, Some(controller))
    }

    /// CR 614.1a, 614.12: a nontoken creature that enters without having
    /// been cast is exiled instead. `was_cast` says whether the object
    /// enters as a resolving spell.
    pub(crate) fn uncast_creature_is_exiled(&self, object_id: ObjectId, was_cast: bool) -> bool {
        if was_cast || !self.has_ponza_rule(PonzaRule::UncastCreaturesAreExiled, None) {
            return false;
        }
        let is_token = self
            .objects
            .get(&object_id)
            .is_none_or(|card| card.is_token());
        !is_token
            && self
                .effective_card_as_entering(object_id)
                .is_some_and(|card| card.card_types.contains(&CardType::Creature))
    }
}
