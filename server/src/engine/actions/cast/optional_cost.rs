use crate::game::card::ObjectId;
use crate::game::casting::{AdditionalCost, CastWay};
use crate::game::mana::ManaCost;
use crate::game::state::GameState;

use super::payment::{base_cost, total_from_pool, ChosenCosts, GenericOff};
use super::resolution_mana::{can_pay_within, Reach};

const NO_X: u32 = 0;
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

/// CR 601.2b: the choices made before the optional costs that set the cost
/// they are added to.
#[derive(Clone, Copy)]
pub(super) struct CastShape<'a> {
    pub(super) way: CastWay,
    pub(super) modes: &'a [u32],
}

impl GameState {
    /// CR 601.2b: the optional additional costs `player_id` may announce
    /// for casting `object_id`, in the order of the card's costs.
    pub(crate) fn optional_cost_offers(
        &self,
        player_id: &str,
        object_id: ObjectId,
    ) -> Vec<OptionalCostOffer> {
        let shape = CastShape {
            way: CastWay::Normal,
            modes: NO_MODES,
        };
        self.payable_optional_costs(player_id, object_id, shape, Reach::Any)
    }

    /// CR 601.2b, 601.2f, 601.2g: the optional additional costs of
    /// `object_id` that `player_id` can pay, each with the total cost of
    /// the cast when it is the one optional cost paid. A cost with mana is
    /// payable when the mana pool and the mana abilities in `reach` pay
    /// that total, with a tax or a cost floor. A cost with no mana adds
    /// nothing to the total.
    pub(super) fn payable_optional_costs(
        &self,
        player_id: &str,
        object_id: ObjectId,
        shape: CastShape,
        reach: Reach,
    ) -> Vec<OptionalCostOffer> {
        let Some(card) = self.objects.get(&object_id) else {
            return vec![];
        };
        (0..)
            .zip(&card.definition.casting.additional_costs)
            .filter(|(_, cost)| cost.optional)
            .filter_map(|(index, cost)| {
                self.payable_optional_cost(player_id, object_id, shape, reach, index, cost)
            })
            .collect()
    }

    fn payable_optional_cost(
        &self,
        player_id: &str,
        object_id: ObjectId,
        shape: CastShape,
        reach: Reach,
        index: u32,
        cost: &AdditionalCost,
    ) -> Option<OptionalCostOffer> {
        let definition = &self.objects.get(&object_id)?.definition;
        let costs = ChosenCosts::new(&definition.casting, shape.way, &[index]);
        let base = base_cost(self, player_id, definition, object_id, &costs, shape.modes).ok()?;
        let total = total_from_pool(
            self,
            player_id,
            definition,
            &base,
            NO_X,
            GenericOff::default(),
        );
        let purpose = self.spell_purpose(object_id);
        let payable =
            cost.mana.is_none() || can_pay_within(self, player_id, &total, NO_X, &purpose, reach);
        payable.then(|| OptionalCostOffer {
            index,
            label: cost.label.clone(),
            mana: cost.mana.clone().unwrap_or(ManaCost { symbols: vec![] }),
            total,
        })
    }
}
