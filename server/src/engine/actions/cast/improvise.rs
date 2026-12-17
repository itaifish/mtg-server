use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaCost;
use crate::game::state::GameState;

use super::super::legality::illegal;
use super::super::ActionError;
use super::ask::ask_improvise;
use super::cost::{generic_mana, total_cost};
use super::{Step, INVALID_IMPROVISE};

/// CR 702.126a: the artifacts the caster taps to pay for generic mana.
pub(super) fn choose_improvise(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    definition: &CardDefinition,
    base: &ManaCost,
    x: u32,
) -> Step<Vec<ObjectId>> {
    if !definition.casting.improvise {
        return Ok(ControlFlow::Continue(vec![]));
    }
    let candidates = improvise_candidates(state, player_id, request.object_id);
    let generic = generic_mana(&total_cost(state, player_id, definition, base, x, 0, 0), x);
    let most = generic.min(u32::try_from(candidates.len()).unwrap_or(u32::MAX));
    Ok(match &request.improvise {
        Some(chosen) => {
            check_improvise(chosen, &candidates, most)?;
            ControlFlow::Continue(chosen.clone())
        }
        None if most == 0 => ControlFlow::Continue(vec![]),
        None => {
            ask_improvise(state, player_id, request.clone(), &candidates, most);
            ControlFlow::Break(())
        }
    })
}

/// CR 702.126a: the untapped artifacts the caster controls.
fn improvise_candidates(state: &GameState, player_id: &str, spell: ObjectId) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| *object_id != spell)
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id && !card.tapped)
                && state
                    .effective_card(*object_id)
                    .is_some_and(|card| card.card_types.contains(&CardType::Artifact))
        })
        .collect()
}

fn check_improvise(
    chosen: &[ObjectId],
    candidates: &[ObjectId],
    most: u32,
) -> Result<(), ActionError> {
    let all_valid = chosen.iter().enumerate().all(|(position, object_id)| {
        candidates.contains(object_id) && !chosen[..position].contains(object_id)
    });
    if !all_valid || chosen.len() > most as usize {
        return Err(illegal(INVALID_IMPROVISE));
    }
    Ok(())
}
