use crate::game::card::{CardType, ObjectId};
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::state::GameState;

use super::RuleAbility;

/// CR 106.12b: the one mana a land that would make more makes instead.
const REPLACED_LAND_MANA: u32 = 1;
const REPLACED_FROM_AMOUNT: u32 = 2;

impl GameState {
    /// CR 106.12b, 614.1a: the mana that `source_id` makes in place of
    /// `produced`.
    pub fn replaced_mana(
        &self,
        source_id: ObjectId,
        produced: Vec<ManaProduction>,
    ) -> Vec<ManaProduction> {
        let total: u32 = produced.iter().map(|production| production.amount).sum();
        let is_land = self
            .effective_card(source_id)
            .is_some_and(|card| card.card_types.contains(&CardType::Land));
        let replaced = is_land
            && total >= REPLACED_FROM_AMOUNT
            && self
                .rule_abilities()
                .iter()
                .any(|(_, rule)| matches!(rule, RuleAbility::LandManaBecomesOneColorless));
        if replaced {
            vec![ManaProduction::new(ManaType::Colorless, REPLACED_LAND_MANA)]
        } else {
            produced
        }
    }
}
