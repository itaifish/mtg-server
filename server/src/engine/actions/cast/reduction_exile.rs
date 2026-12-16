use std::ops::ControlFlow;

use crate::game::card::ObjectId;
use crate::game::casting::{CastChoice, CastRequest};
use crate::game::mana::Color;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};

use super::super::legality::{hand_exile_candidates, illegal};
use super::ask::ask;
use super::payment::ChosenCosts;
use super::Step;

pub(crate) const INVALID_REDUCTION_EXILE: &str =
    "each card exiled for the lower cost is a different card of the named color in your hand";
const REDUCTION_EXILE_PROMPT: &str =
    "Choose any number of cards to exile from your hand. Each one lowers the cost";
const NO_CARD: u32 = 0;

/// CR 601.2b, 601.2h: the cards the caster exiles from their hand for a
/// lower cost, from the cast or from a decision. No card is a valid
/// answer, and a hand with no such card asks nothing.
pub(super) fn choose_reduction_exile(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    colors: &[Color],
) -> Step<Vec<ObjectId>> {
    let candidates = hand_exile_candidates(state, player_id, request.object_id, colors);
    if let Some(chosen) = &request.cost_objects {
        let valid = chosen.iter().enumerate().all(|(position, card)| {
            candidates.contains(card) && !chosen[..position].contains(card)
        });
        if !valid {
            return Err(illegal(INVALID_REDUCTION_EXILE));
        }
        return Ok(ControlFlow::Continue(chosen.clone()));
    }
    if candidates.is_empty() {
        return Ok(ControlFlow::Continue(vec![]));
    }
    let kind = DecisionKind::ChooseObjects {
        min: NO_CARD,
        max: u32::try_from(candidates.len()).unwrap_or(u32::MAX),
        legal: candidates.into_iter().map(SpellTarget::Object).collect(),
        reveal_hidden: false,
        allow_repeats: false,
    };
    ask(
        state,
        player_id,
        request.clone(),
        CastChoice::CostObjects,
        kind,
        REDUCTION_EXILE_PROMPT.into(),
    );
    Ok(ControlFlow::Break(()))
}

/// The generic mana that the cards exiled for a lower cost take off.
pub(super) fn reduction_for(costs: &ChosenCosts, exiled: &[ObjectId]) -> u32 {
    costs
        .hand_exile_for_reduction()
        .map_or(0, |(_, generic_each)| {
            generic_each.saturating_mul(u32::try_from(exiled.len()).unwrap_or(u32::MAX))
        })
}
