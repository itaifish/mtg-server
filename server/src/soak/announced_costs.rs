use rand::seq::SliceRandom;
use rand::Rng;
use rand_chacha::ChaCha8Rng;

use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaCost, SymbolPayment};
use crate::game::state::GameState;

use super::mana::payment_from_pool;

/// CR 601.2b: the extended bot announces an optional cost in the cast
/// action this often. The rest of the time the engine asks for it with a
/// decision.
const ANNOUNCE_CHANCE: f64 = 0.5;
/// CR 601.2h: a cast that announces a cost names the mana of each symbol
/// this often, as a client does. The rest of the time the engine pays from
/// the pool.
const NAMED_PAYMENT_CHANCE: f64 = 0.5;

/// CR 601.2b: one optional cost the bot announces in the cast action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AnnouncedCost {
    index: u32,
    /// CR 601.2f: the total cost of the cast with the cost paid.
    pub(super) total: ManaCost,
    pub(super) names_payment: bool,
}

impl AnnouncedCost {
    /// `None` for a card with no optional cost, with nothing taken from
    /// `rng`.
    pub(super) fn draw(
        rng: &mut ChaCha8Rng,
        state: &GameState,
        player: &str,
        object_id: ObjectId,
    ) -> Option<Self> {
        let offers = state.optional_cost_offers(player, object_id);
        if offers.is_empty() || !rng.gen_bool(ANNOUNCE_CHANCE) {
            return None;
        }
        let offer = offers.choose(rng)?;
        Some(Self {
            index: offer.index,
            total: offer.total.clone(),
            names_payment: rng.gen_bool(NAMED_PAYMENT_CHANCE),
        })
    }

    pub(super) fn request(&self, request: &CastRequest) -> CastRequest {
        CastRequest {
            optional_costs: Some(vec![self.index]),
            ..request.clone()
        }
    }
}

/// CR 601.2h: one payment per symbol of `total` out of the mana pool of
/// `player`.
pub(super) fn named_payment(
    state: &GameState,
    player: &str,
    total: &ManaCost,
) -> Vec<SymbolPayment> {
    let pool = state
        .get_player(player)
        .map(|player| player.mana_pool.clone())
        .unwrap_or_default();
    payment_from_pool(&pool, total)
        .into_iter()
        .map(|paid_with| SymbolPayment { paid_with })
        .collect()
}
