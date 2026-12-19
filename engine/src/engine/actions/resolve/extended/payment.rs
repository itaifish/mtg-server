use crate::engine::actions::ActionError;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, PlayerCost};
use crate::game::effect::{target_requirements, Effect};
use crate::game::event::PendingTrigger;
use crate::game::state::{
    AnswerContinuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};

use super::{continuation, unhandled};

const ENERGY_PROMPT: &str = "Choose how much {E} to pay";

/// Optional costs paid as the effect resolves.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    match effect {
        ExtendedEffect::MayPay {
            cost,
            then,
            description,
        } => {
            if can_pay(state, controller, cost) {
                let pay = ExtendedEffect::PayAndTrigger {
                    cost: cost.clone(),
                    then: then.clone(),
                    description: description.clone(),
                };
                let answer = AnswerContinuation::YesNo {
                    yes: vec![pay.into()],
                    no: vec![],
                };
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::YesNo,
                    prompt: format!("Pay {}?", cost_text(cost)),
                    continuation: continuation(context, work, completion, answer),
                });
            }
        }
        // CR 603.12: the reflexive ability triggers when the cost is paid.
        ExtendedEffect::PayAndTrigger {
            cost,
            then,
            description,
        } => {
            if pay(state, controller, cost) {
                state.pending_triggers.push(PendingTrigger {
                    source_id: context.source_id,
                    controller: controller.clone(),
                    effect: then.clone(),
                    needs_targets: !target_requirements(then).is_empty(),
                    target_optional: false,
                    description: description.clone(),
                });
            }
        }
        ExtendedEffect::PayAnyAmountOfEnergy { then } => {
            let max = state
                .get_player(controller)
                .map_or(0, |player| player.energy);
            let answer = AnswerContinuation::Extended(ExtendedAnswer::PayEnergy {
                then: Box::new(then.clone()),
            });
            state.pending_decision = Some(PendingDecision {
                player_id: controller.clone(),
                kind: DecisionKind::ChooseNumber { min: 0, max },
                prompt: ENERGY_PROMPT.into(),
                continuation: continuation(context, work, completion, answer),
            });
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}

fn can_pay(state: &GameState, player_id: &str, cost: &PlayerCost) -> bool {
    match cost {
        PlayerCost::Energy(amount) => state
            .get_player(player_id)
            .is_some_and(|player| player.energy >= *amount),
        PlayerCost::Life(amount) => state.can_pay_life(player_id, *amount),
    }
}

fn pay(state: &mut GameState, player_id: &str, cost: &PlayerCost) -> bool {
    match cost {
        PlayerCost::Energy(amount) => state.pay_energy(player_id, *amount),
        PlayerCost::Life(amount) => state.pay_life(player_id, *amount),
    }
}

fn cost_text(cost: &PlayerCost) -> String {
    match cost {
        PlayerCost::Energy(amount) => "{E}".repeat(*amount as usize),
        PlayerCost::Life(amount) => format!("{amount} life"),
    }
}
