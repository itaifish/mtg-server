use crate::game::effect::Effect;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};

use super::super::activate::{choose_cost_object, continue_activation};
use super::super::selector::condition_holds_from;
use super::super::ActionError;
use super::unimplemented;

/// Effects that pick which other effects resolve, and resumed activations.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::Sequence(effects) => {
            for child in effects.iter().rev() {
                work.push(child.clone());
            }
        }
        Effect::Conditional {
            condition,
            then_effect,
            else_effect,
        } => {
            if condition_holds_from(state, condition, &context.controller, context.source_id)? {
                work.push((**then_effect).clone());
            } else if let Some(child) = else_effect {
                work.push((**child).clone());
            }
        }
        Effect::Choose { count, options } => {
            start_choose(state, *count, options, context, work, completion);
        }
        Effect::ActivateStep(activation) => {
            continue_activation(state, activation.clone())?;
        }
        Effect::ActivateChosen {
            activation,
            object_id,
        } => {
            choose_cost_object(state, activation.clone(), *object_id)?;
        }
        _ => return Err(unimplemented(effect)),
    }
    Ok(())
}

fn start_choose(
    state: &mut GameState,
    count: u32,
    options: &[Effect],
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    if count == 0 || options.is_empty() {
        return;
    }
    if count as usize >= options.len() {
        for option in options.iter().rev() {
            work.push(option.clone());
        }
        return;
    }

    let labels = options
        .iter()
        .map(|option| option.name().to_string())
        .collect();
    let continuation = Continuation::new(
        context.clone(),
        work.clone(),
        completion.clone(),
        AnswerContinuation::ChooseOptions {
            options: options.to_vec(),
        },
    );
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: count,
            max: count,
            options: labels,
        },
        prompt: format!("Choose {count} option(s)"),
        continuation,
    });
}
