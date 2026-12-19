use crate::engine::legal_actions::attack_targets;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::{Effect, PlayerSpec, TokenSource, Value};
use crate::game::state::{
    AnswerContinuation, AttackTarget, AttackerInfo, Continuation, GameState, ResolutionCompletion,
    ResolutionContext,
};

use super::super::etb::enter_battlefield_resuming;
use super::super::ActionError;
use super::decision::choose_one_then;
use super::refs::{eval_value, referenced_players, search_player};
use super::tokens::new_token;
use super::unimplemented;

const ATTACK_PROMPT: &str = "Choose what the token attacks";
const LAST_TOKEN: u32 = 1;

/// The tokens of one effect that are still to be created.
struct TokensLeft<'a> {
    token: &'a TokenSource,
    count: u32,
    player: &'a PlayerSpec,
}

/// Tokens that enter the battlefield tapped and attacking.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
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
                // CR 603.6a: the tokens enter at the same time. The group
                // stays open while the controller chooses what each one
                // attacks.
                if state.begin_simultaneous_entry() {
                    work.push(EntryEffect::Finish.into());
                }
                let left = TokensLeft {
                    token,
                    count,
                    player,
                };
                ask_attack_target(state, &left, context, work, completion)?;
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
            work.push(Effect::AddAttacker {
                token: token.clone(),
                token_id: id,
                remaining: *remaining,
                player: player.clone(),
                target: target.clone(),
            });
            let resume = Continuation::effects(context.clone(), work.clone(), completion.clone());
            enter_battlefield_resuming(state, id, Some(resume))?;
        }
        Effect::AddAttacker {
            token,
            token_id,
            remaining,
            player,
            target,
        } => {
            tap(state, *token_id);
            add_attacker(state, *token_id, target, context);
            if *remaining > LAST_TOKEN {
                let left = TokensLeft {
                    token,
                    count: *remaining - LAST_TOKEN,
                    player,
                };
                ask_attack_target(state, &left, context, work, completion)?;
            }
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
    left: &TokensLeft,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, left.player, context);
    let targets = attack_targets(state, &player_id);
    if targets.is_empty() {
        return enter_tapped_without_target(state, &player_id, left, context, work, completion);
    }
    let options: Vec<String> = targets.iter().map(attack_label).collect();
    let effects = targets
        .into_iter()
        .map(|target| Effect::SetAttacking {
            token: left.token.clone(),
            remaining: left.count,
            player: left.player.clone(),
            target,
        })
        .collect();
    let continuation = Continuation::new(
        context.clone(),
        work.clone(),
        completion.clone(),
        AnswerContinuation::ChooseOptions { options: effects },
    );
    state.pending_decision = Some(choose_one_then(
        player_id,
        ATTACK_PROMPT,
        options,
        continuation,
    ));
    Ok(())
}

/// CR 508.4: with nothing to attack, the token enters tapped and is not
/// attacking. The tokens after it are created next.
fn enter_tapped_without_target(
    state: &mut GameState,
    player_id: &str,
    left: &TokensLeft,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let id = new_token(state, player_id, left.token, context)?;
    if left.count > LAST_TOKEN {
        work.push(Effect::CreateTokenAttacking {
            token: left.token.clone(),
            count: Value::Constant(left.count - LAST_TOKEN),
            player: left.player.clone(),
        });
    }
    work.push(Effect::SetTapped {
        object_id: id,
        tapped: true,
    });
    let resume = Continuation::effects(context.clone(), work.clone(), completion.clone());
    enter_battlefield_resuming(state, id, Some(resume))?;
    Ok(())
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
    token_id: ObjectId,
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
