use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::mana::ManaCost;
use crate::game::state::GameState;

use super::cost::total_cost;
use super::payment::{base_cost, ChosenCosts};

const NO_X: u32 = 0;
const NO_LIFE_SYMBOLS: u32 = 0;
const NO_CHOSEN_REDUCTION: u32 = 0;
const NO_MODES: &[u32] = &[];

/// CR 118.8: an optional additional cost of a card, with the total cost of
/// casting the card for its mana cost with this cost paid (CR 601.2f).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionalCostOffer {
    pub(crate) index: u32,
    pub(crate) label: String,
    pub(crate) mana: ManaCost,
    pub(crate) total: ManaCost,
}

impl GameState {
    /// CR 601.2b: the optional additional costs `player_id` may announce
    /// for casting `object_id`, in the order of the card's costs.
    pub(crate) fn optional_cost_offers(
        &self,
        player_id: &str,
        object_id: ObjectId,
    ) -> Vec<OptionalCostOffer> {
        let Some(definition) = self.objects.get(&object_id).map(|card| &card.definition) else {
            return vec![];
        };
        (0..)
            .zip(&definition.casting.additional_costs)
            .filter(|(_, cost)| cost.optional)
            .filter_map(|(index, cost)| {
                let costs = ChosenCosts::new(&definition.casting, CastWay::Normal, &[index]);
                let base =
                    base_cost(self, player_id, definition, object_id, &costs, NO_MODES).ok()?;
                let total = total_cost(
                    self,
                    player_id,
                    definition,
                    &base,
                    NO_X,
                    NO_LIFE_SYMBOLS,
                    NO_CHOSEN_REDUCTION,
                );
                Some(OptionalCostOffer {
                    index,
                    label: cost.label.clone(),
                    mana: cost.mana.clone().unwrap_or(ManaCost { symbols: vec![] }),
                    total,
                })
            })
            .collect()
    }
}
