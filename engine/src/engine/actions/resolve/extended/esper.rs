use crate::engine::actions::mana_payment::pay_with_sources;
use crate::engine::actions::ActionError;
use crate::game::effect::esper::EsperEffect;
use crate::game::effect::{Effect, TokenSource};
use crate::game::state::{GameState, ResolutionCompletion, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_objects;
use super::super::tokens::create_tokens_for;
use super::stack_objects::counter_unless_paid;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &EsperEffect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        EsperEffect::CounterThenControllerCreates { spell, token } => {
            let mut controllers = vec![];
            for entry_id in referenced_objects(state, spell, context)? {
                let Some(entry) = state.stack.entry(entry_id) else {
                    continue;
                };
                controllers.push(entry.controller.clone());
                state.counter_stack_entry(entry_id);
            }
            let token = TokenSource::Defined(token.clone());
            create_tokens_for(state, &token, &controllers, context, work, completion)?;
        }
        EsperEffect::CounterUnlessPaysExiling { spell, cost } => {
            for entry_id in referenced_objects(state, spell, context)? {
                counter_unless_paid(
                    state,
                    entry_id,
                    cost,
                    ZoneType::Exile,
                    context,
                    work,
                    completion,
                );
                if state.pending_decision.is_some() {
                    break;
                }
            }
        }
        EsperEffect::PayOrExile {
            player,
            cost,
            entry,
        } => {
            if pay_with_sources(state, player, cost).is_err() {
                state.counter_stack_entry_to(*entry, ZoneType::Exile);
            }
        }
    }
    Ok(())
}
