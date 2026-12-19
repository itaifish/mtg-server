use crate::game::effect::entry::EntryEffect;
use crate::game::effect::Effect;
use crate::game::state::{GameState, ResolutionCompletion, ResolutionContext};

use super::super::ActionError;
use super::tokens::create_tokens_for;

/// CR 603.6a: the steps of permanents that enter the battlefield together.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &EntryEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        EntryEffect::Together { effects } => {
            if state.begin_simultaneous_entry() {
                work.push(EntryEffect::Finish.into());
            }
            work.extend(effects.iter().rev().cloned());
        }
        EntryEffect::Finish => state.finish_simultaneous_entry(),
        EntryEffect::CreateTokens { token, owners } => {
            create_tokens_for(state, token, owners, context, work, completion)?;
        }
    }
    Ok(())
}
