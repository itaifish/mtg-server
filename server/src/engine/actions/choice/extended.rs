use crate::engine::actions::cast::answer_cast_choice;
use crate::engine::actions::legality::illegal;
use crate::engine::actions::resolve::deck::{continue_type_cull, finish_discard_then_draw};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::state::{Continuation, DecisionAnswer, GameState, PendingDecision};

use super::{
    finish_decision, object_targets, resume_continuation, resume_with_effects, WRONG_CONTINUATION,
};

const NOT_ENOUGH_ENERGY: &str = "not enough {E} to pay";

pub(super) fn apply(
    state: &mut GameState,
    extended: ExtendedAnswer,
    answer: DecisionAnswer,
    mut continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    match (extended, answer) {
        (ExtendedAnswer::PayEnergy { then }, DecisionAnswer::Number(amount)) => {
            if !state.pay_energy(&decision.player_id, amount) {
                return Err(illegal(NOT_ENOUGH_ENERGY));
            }
            // CR 107.3: the effect that follows reads the amount as X.
            continuation.context.x = amount;
            state.pending_decision = None;
            resume_with_effects(state, continuation, decision, vec![*then])
        }
        (ExtendedAnswer::MoveChosen { destination }, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            for object_id in objects {
                state.move_object(object_id, destination);
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::PutOnBottom, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            put_on_bottom(state, &objects);
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::Cast { request, choice }, answer) => {
            state.pending_decision = None;
            match answer_cast_choice(state, &decision.player_id, *request, choice, answer) {
                Ok(_) => finish_decision(state),
                // CR 730.1: a cast that turns out to be illegal is undone.
                // Nothing was paid, so the cast is dropped.
                Err(ActionError::Illegal(reason)) => {
                    tracing::info!(player_id = decision.player_id, reason, "cast abandoned");
                    state.pending_decision = None;
                    finish_decision(state)
                }
                Err(error) => {
                    state.pending_decision = Some(decision);
                    Err(error)
                }
            }
        }
        (ExtendedAnswer::DiscardThenDraw { draw, token, .. }, DecisionAnswer::Objects(targets)) => {
            let discarded = object_targets(&targets)?;
            state.pending_decision = None;
            finish_discard_then_draw(
                state,
                &continuation.context,
                &discarded,
                draw,
                token.map(|token| *token),
            );
            finish_decision(state)
        }
        (
            ExtendedAnswer::TypeCull {
                opponent,
                remaining_opponents,
                kept,
                stage,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            let chosen = object_targets(&targets)?
                .first()
                .copied()
                .ok_or_else(|| illegal(WRONG_CONTINUATION))?;
            state.pending_decision = None;
            continue_type_cull(
                state,
                &continuation.context,
                opponent,
                remaining_opponents,
                kept,
                stage,
                chosen,
                &continuation.remaining,
                &continuation.completion,
            )?;
            finish_decision(state)
        }
        _ => Err(illegal(WRONG_CONTINUATION)),
    }
}

/// CR 701.22a: the cards go to the bottom of the library they are in. The
/// bottom is the first element.
fn put_on_bottom(state: &mut GameState, objects: &[ObjectId]) {
    for zones in state.player_zones.values_mut() {
        for object_id in objects {
            if let Some(position) = zones.library.iter().position(|card| card == object_id) {
                zones.library.remove(position);
                zones.library.insert(0, *object_id);
            }
        }
    }
}
