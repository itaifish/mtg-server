use crate::engine::legal_actions::attack_targets;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, TokenSource};
use crate::game::state::{
    AttackTarget, AttackerInfo, Continuation, GameState, ResolutionCompletion, ResolutionContext,
};

use super::super::etb::{enter_battlefield_resuming, Entry};
use super::super::ActionError;
use super::decision::choose_one;
use super::refs::{eval_value, referenced_players, search_player};
use super::tokens::new_token;
use super::unimplemented;

const ATTACK_PROMPT: &str = "Choose what the token attacks";

/// Tokens that enter the battlefield tapped and attacking.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::CreateTokenAttacking {
            token,
            count,
            player,
        } => {
            let count = eval_value(state, count, context)?;
            if count > 0 {
                ask_attack_target(state, token, count, player, context);
            }
        }
        Effect::SetAttacking {
            token,
            remaining,
            player,
            target,
        } => {
            let owner = referenced_players(state, player, context)
                .first()
                .cloned()
                .unwrap_or_else(|| context.controller.clone());
            let id = new_token(state, &owner, token, context)?;
            let resume = Continuation::effects(
                context.clone(),
                vec![Effect::AddAttacker {
                    token: token.clone(),
                    token_id: id,
                    remaining: *remaining,
                    player: player.clone(),
                    target: target.clone(),
                }],
                completion.clone(),
            );
            if enter_battlefield_resuming(state, id, Some(resume))? == Entry::Entered {
                tap(state, id);
                add_attacker(state, token, id, *remaining, player, target, context);
            }
        }
        Effect::AddAttacker {
            token,
            token_id,
            remaining,
            player,
            target,
        } => {
            tap(state, *token_id);
            add_attacker(state, token, *token_id, *remaining, player, target, context);
        }
        _ => return Err(unimplemented(effect)),
    }
    Ok(())
}

fn tap(state: &mut GameState, object_id: ObjectId) {
    if let Some(card) = state.objects.get_mut(&object_id) {
        card.tapped = true;
    }
}

/// CR 508.4: the controller chooses which defending player or planeswalker
/// each token attacks as it enters.
fn ask_attack_target(
    state: &mut GameState,
    token: &TokenSource,
    remaining: u32,
    player: &PlayerSpec,
    context: &ResolutionContext,
) {
    let player_id = search_player(state, player, context);
    let targets = attack_targets(state, &player_id);
    if targets.is_empty() {
        enter_tapped_without_target(state, &player_id, token, context);
        return;
    }
    let options: Vec<String> = targets.iter().map(attack_label).collect();
    let effects = targets
        .into_iter()
        .map(|target| Effect::SetAttacking {
            token: token.clone(),
            remaining,
            player: player.clone(),
            target,
        })
        .collect();
    state.pending_decision = Some(choose_one(player_id, ATTACK_PROMPT, options, effects));
}

fn enter_tapped_without_target(
    state: &mut GameState,
    player_id: &str,
    token: &TokenSource,
    context: &ResolutionContext,
) {
    let Ok(id) = new_token(state, player_id, token, context) else {
        return;
    };
    let resume = Continuation::effects(
        context.clone(),
        vec![Effect::SetTapped {
            object_id: id,
            tapped: true,
        }],
        ResolutionCompletion::Nothing,
    );
    if enter_battlefield_resuming(state, id, Some(resume)).is_ok() {
        tap(state, id);
    }
}

fn attack_label(target: &AttackTarget) -> String {
    match target {
        AttackTarget::Player(id) => format!("Attack {id}"),
        AttackTarget::Planeswalker(id) => format!("Attack planeswalker {id}"),
        AttackTarget::Battle(id) => format!("Attack battle {id}"),
    }
}

fn add_attacker(
    state: &mut GameState,
    token: &TokenSource,
    token_id: ObjectId,
    remaining: u32,
    player: &PlayerSpec,
    target: &AttackTarget,
    context: &ResolutionContext,
) {
    let Some(mut combat) = state.combat.clone() else {
        return;
    };
    let controller = state
        .objects
        .get(&token_id)
        .map(|card| card.controller().clone())
        .unwrap_or_else(|| context.controller.clone());
    if is_legal_attack_target(state, &controller, target) {
        combat.attackers.push(AttackerInfo {
            object_id: token_id,
            target: target.clone(),
        });
        state.combat = Some(combat);
    }
    if remaining > 1 {
        ask_attack_target(state, token, remaining - 1, player, context);
    }
}

fn is_legal_attack_target(state: &GameState, controller: &str, target: &AttackTarget) -> bool {
    let (object_id, card_type) = match target {
        AttackTarget::Player(player_id) => {
            return player_id != controller && state.living_turn_order.contains(player_id);
        }
        AttackTarget::Planeswalker(object_id) => (object_id, CardType::Planeswalker),
        AttackTarget::Battle(object_id) => (object_id, CardType::Battle),
    };
    state.battlefield.contains(object_id)
        && state.objects.get(object_id).is_some_and(|card| {
            card.controller() != controller
                && state
                    .effective_card(*object_id)
                    .is_some_and(|effective| effective.card_types.contains(&card_type))
        })
}
