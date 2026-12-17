use crate::cards::tokens::by_name as named_token;
use crate::game::card::{CardDefinition, CardInstance, ObjectId};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::{Effect, PlayerSpec, TokenDefinition, TokenSource, Value};
use crate::game::state::{Continuation, GameState, ResolutionCompletion, ResolutionContext};

use super::super::etb::{enter_battlefield_resuming, Entry};
use super::super::legality::illegal;
use super::super::ActionError;
use super::refs::{eval_value, referenced_players, referenced_targets, target_object};

const TOKEN_COPY: &str = "a token that is a copy";

pub(super) fn create_tokens(
    state: &mut GameState,
    token: &TokenSource,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let count = eval_value(state, count, context)?;
    // CR 603.6a: the tokens enter at the same time. A token that waits on a
    // choice as it enters keeps the group open until the work after it.
    let opens_group = state.begin_simultaneous_entry();
    let mut after = work.to_vec();
    if opens_group {
        after.push(LivingEndEffect::FinishReturn.into());
    }
    for player_id in referenced_players(state, player, context) {
        for _ in 0..count {
            let resume = Continuation::effects(context.clone(), after.clone(), completion.clone());
            match create_token(state, &player_id, token, context, Some(resume)) {
                Ok(Entry::Entered) => {}
                Ok(Entry::AwaitsChoice) => return Ok(()),
                Err(error) => {
                    if opens_group {
                        state.finish_simultaneous_entry();
                    }
                    return Err(error);
                }
            }
        }
    }
    if opens_group {
        state.finish_simultaneous_entry();
    }
    Ok(())
}

/// CR 111.2: the player who creates a token is its owner.
fn create_token(
    state: &mut GameState,
    owner: &str,
    source: &TokenSource,
    context: &ResolutionContext,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    let id = new_token(state, owner, source, context)?;
    enter_battlefield_resuming(state, id, resume)
}

/// Creates a token object in no zone and returns its id.
pub(super) fn new_token(
    state: &mut GameState,
    owner: &str,
    source: &TokenSource,
    context: &ResolutionContext,
) -> Result<ObjectId, ActionError> {
    let definition = token_definition(state, source, context)?;
    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    Ok(id)
}

/// CR 707.2: a token that is a copy takes the copiable values of the
/// object it copies. Continuous effects on that object are not copied.
fn token_definition(
    state: &GameState,
    source: &TokenSource,
    context: &ResolutionContext,
) -> Result<CardDefinition, ActionError> {
    match source {
        TokenSource::Defined(token) => Ok(token.as_ref().clone().into()),
        TokenSource::Named(name) => named_token(name)
            .map(Into::into)
            .ok_or_else(|| illegal(TOKEN_COPY)),
        TokenSource::CopyOf(target) => {
            let object_id = referenced_targets(state, target, context)?
                .into_iter()
                .find_map(target_object)
                .ok_or_else(|| illegal(TOKEN_COPY))?;
            token_definition_of_object(state, object_id)
        }
    }
}

/// CR 707.2: the copiable values of the object `object_id`.
pub(super) fn token_definition_of_object(
    state: &GameState,
    object_id: ObjectId,
) -> Result<CardDefinition, ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(TOKEN_COPY))?;
    let mut definition = card.definition.clone();
    // CR 707.2, 712.8e: a copy takes only the face that is up, so it is
    // not a double-faced card and cannot transform.
    definition.back_face = None;
    definition.token_source = Some(TokenDefinition {
        name: definition.name.clone(),
        card_types: definition.card_types.clone(),
        subtypes: definition.subtypes.clone(),
        colors: definition.colors.clone(),
        power: definition.power,
        toughness: definition.toughness,
        keywords: definition.keywords.clone(),
        abilities: definition.abilities.clone(),
    });
    Ok(definition)
}
