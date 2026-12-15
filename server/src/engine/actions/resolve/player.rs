use crate::game::card::ObjectId;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::state::{
    AnswerContinuation, Continuation, GameState, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::choice::discard_decision;
use super::super::ActionError;
use super::refs::{damage_target, eval_value, referenced_players, referenced_targets};
use super::unimplemented;

/// Damage, life, cards, mana and energy for players.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::DealDamage { amount, target } => {
            let amount = eval_value(state, amount, context)?;
            for target in referenced_targets(state, target, context)? {
                state.deal_damage(context.source_id, damage_target(target), amount, false);
            }
        }
        Effect::GainLife { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.gain_life(&player_id, amount);
            }
        }
        Effect::LoseLife { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.lose_life(&player_id, amount);
            }
        }
        Effect::DrawCards { count, player } => {
            let count = eval_value(state, count, context)?;
            for player_id in referenced_players(state, player, context) {
                for _ in 0..count {
                    state.draw_card(&player_id);
                }
            }
        }
        Effect::Discard { count, player } => {
            start_discard(state, count, player, context, work, completion)?;
        }
        Effect::Mill { count, player } => {
            let count = eval_value(state, count, context)?;
            for player_id in referenced_players(state, player, context) {
                mill(state, &player_id, count);
            }
        }
        Effect::AddMana {
            mana_type,
            amount,
            player,
        } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.add_mana(&player_id, *mana_type, amount);
            }
        }
        Effect::GainEnergy { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.gain_energy(&player_id, amount);
            }
        }
        _ => return Err(unimplemented(effect)),
    }
    Ok(())
}

/// CR 701.8a: the discarding player chooses the cards. A player with no
/// more cards than the count discards their hand without a choice.
fn start_discard(
    state: &mut GameState,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let count = eval_value(state, count, context)?;
    if count == 0 {
        return Ok(());
    }

    let players = referenced_players(state, player, context);
    let mut players = players.into_iter().peekable();
    while let Some(player_id) = players.next() {
        let hand: Vec<ObjectId> = state
            .player_zones
            .get(&player_id)
            .map(|zones| zones.hand.iter().copied().collect())
            .unwrap_or_default();
        if hand.is_empty() {
            continue;
        }
        if hand.len() as u32 <= count {
            for object_id in hand {
                state.move_object(object_id, ZoneType::Graveyard);
            }
            continue;
        }

        let continuation = Continuation::new(
            context.clone(),
            work.to_vec(),
            completion.clone(),
            AnswerContinuation::Continue,
        );
        state.pending_decision = Some(discard_decision(
            state,
            &player_id,
            count,
            players.collect(),
            continuation,
        ));
        return Ok(());
    }
    Ok(())
}

/// CR 701.17a
fn mill(state: &mut GameState, player_id: &str, count: u32) {
    for _ in 0..count {
        let top = state
            .player_zones
            .get(player_id)
            .and_then(|zones| zones.library.last().copied());
        let Some(top) = top else {
            return;
        };
        state.send_to_graveyard(top);
    }
}
