use std::ops::ControlFlow;

use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::state::GameState;

use super::super::legality::illegal;
use super::ask::ask_discard;
use super::payment::ChosenCosts;
use super::Step;

pub(crate) const INVALID_DISCARD: &str =
    "the cost discards that many different other cards from your hand";

/// CR 701.9a, 601.2h: the cards the caster discards for the cost, from the
/// cast or from a decision.
pub(super) fn choose_discard(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    costs: &ChosenCosts,
) -> Step<Vec<ObjectId>> {
    let Some(count) = costs.discard() else {
        return Ok(ControlFlow::Continue(vec![]));
    };
    let candidates = if costs.discards_lands() {
        land_discard_candidates(state, player_id, request.object_id)
    } else {
        discard_candidates(state, player_id, request.object_id)
    };
    Ok(match &request.cost_objects {
        Some(chosen) => {
            let valid = chosen.len() == count as usize
                && chosen.iter().enumerate().all(|(position, card)| {
                    candidates.contains(card) && !chosen[..position].contains(card)
                });
            if !valid {
                return Err(illegal(INVALID_DISCARD));
            }
            ControlFlow::Continue(chosen.clone())
        }
        None => {
            ask_discard(state, player_id, request.clone(), &candidates, count);
            ControlFlow::Break(())
        }
    })
}

/// The cards in the player's hand other than the spell being cast.
pub(crate) fn discard_candidates(
    state: &GameState,
    player_id: &str,
    spell: ObjectId,
) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .filter(|card| *card != spell)
                .collect()
        })
        .unwrap_or_default()
}

/// CR 702.81a: the land cards in the player's hand other than the spell.
pub(crate) fn land_discard_candidates(
    state: &GameState,
    player_id: &str,
    spell: ObjectId,
) -> Vec<ObjectId> {
    discard_candidates(state, player_id, spell)
        .into_iter()
        .filter(|card| {
            state
                .objects
                .get(card)
                .is_some_and(|card| card.definition.card_types.contains(&CardType::Land))
        })
        .collect()
}
