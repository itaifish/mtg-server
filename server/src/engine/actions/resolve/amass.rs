use crate::cards::tokens::army;
use crate::game::card::ObjectId;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, PlayerSpec, TokenSource, Value};
use crate::game::state::{Continuation, GameState, ResolutionCompletion, ResolutionContext};

use super::super::etb::{enter_battlefield_resuming, Entry};
use super::super::ActionError;
use super::decision::{choose_one, object_names};
use super::refs::{eval_value, search_player};
use super::tokens::new_token;
use super::unimplemented;

const ARMY: &str = "Army";
const AMASS_PROMPT: &str = "Choose an Army to amass";

pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::Amass {
            subtype,
            count,
            player,
        } => {
            let count = eval_value(state, count, context)?;
            amass(state, subtype, count, player, context, completion)
        }
        Effect::AmassChosen {
            army_id,
            subtype,
            count,
        } => {
            let count = eval_value(state, count, context)?;
            finish_amass(state, *army_id, subtype, count);
            Ok(())
        }
        _ => Err(unimplemented(effect)),
    }
}

fn amass(
    state: &mut GameState,
    subtype: &str,
    count: u32,
    player: &PlayerSpec,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, player, context);
    let armies = armies_of(state, &player_id);

    if armies.is_empty() {
        let token = TokenSource::Defined(Box::new(army(subtype)));
        let id = new_token(state, &player_id, &token, context)?;
        let resume = Continuation::effects(
            context.clone(),
            vec![amass_chosen(id, subtype, count)],
            completion.clone(),
        );
        if enter_battlefield_resuming(state, id, Some(resume))? == Entry::Entered {
            finish_amass(state, id, subtype, count);
        }
        return Ok(());
    }

    if armies.len() == 1 {
        finish_amass(state, armies[0], subtype, count);
        return Ok(());
    }

    let options = object_names(state, &armies);
    let effects = armies
        .into_iter()
        .map(|army_id| amass_chosen(army_id, subtype, count))
        .collect();
    state.pending_decision = Some(choose_one(player_id, AMASS_PROMPT, options, effects));
    Ok(())
}

fn armies_of(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
                && state.effective_card(**object_id).is_some_and(|card| {
                    card.is_creature() && card.subtypes.iter().any(|candidate| candidate == ARMY)
                })
        })
        .copied()
        .collect()
}

fn amass_chosen(army_id: ObjectId, subtype: &str, count: u32) -> Effect {
    Effect::AmassChosen {
        army_id,
        subtype: subtype.to_string(),
        count: Value::Constant(count),
    }
}

/// CR 701.47a: put N +1/+1 counters on the Army and make it the subtype in
/// addition to its other types.
fn finish_amass(state: &mut GameState, army_id: ObjectId, subtype: &str, count: u32) {
    if let Some(card) = state.objects.get_mut(&army_id) {
        card.add_counters(CounterType::plus_one_plus_one(), count);
    }
    let already_has_subtype = state
        .effective_card(army_id)
        .is_some_and(|card| card.subtypes.iter().any(|existing| existing == subtype));
    if !already_has_subtype {
        state.continuous_effects.add(ContinuousEffect::new(
            army_id,
            Layer::Type,
            Duration::WhileSourceOnBattlefield,
            AffectedSelector::Object(army_id),
            Modification::AddTypes {
                card_types: vec![],
                subtypes: vec![subtype.to_string()],
                supertypes: vec![],
            },
        ));
    }
}
