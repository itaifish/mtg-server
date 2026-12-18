use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::burn::{BurnAmount, BurnEffect, BurnStep};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::{Effect, Value};
use crate::game::event::DamageTarget;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionKind, Deflection, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_objects;
use super::continuation;
use super::players::defending_player;

const DEFLECT_PROMPT: &str = "Choose a source. The next damage it would deal to you this turn is prevented and dealt to its controller";
const ONE_SOURCE: u32 = 1;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &BurnEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        BurnEffect::DamageThatPlayer { amount, player } => {
            if let Some(player_id) = player {
                let amount = match amount {
                    BurnAmount::Fixed(amount) => *amount,
                    BurnAmount::NoncreatureSpellsCastThisTurn => {
                        state.turn_trackers.noncreature_spells_cast_by(player_id)
                    }
                };
                let target = DamageTarget::Player(player_id.clone());
                state.deal_damage(context.source_id, target, amount, false);
            }
        }
        BurnEffect::DefenderRevealsTop => {
            if let Some(defender) = defending_player(state, context.source_id) {
                reveal_top(state, &defender);
            }
        }
        BurnEffect::DealThatMuchDamage { amount, target } => {
            work.push(Effect::DealDamage {
                amount: Value::Constant(*amount),
                target: target.clone(),
            });
        }
        BurnEffect::DamageByTargetColor {
            target,
            amount,
            raised,
            colors,
        } => {
            let has_color =
                referenced_objects(state, target, context)?
                    .into_iter()
                    .any(|object_id| {
                        state.effective_card(object_id).is_some_and(|card| {
                            card.colors.iter().any(|color| colors.contains(color))
                        })
                    });
            let amount = if has_color { *raised } else { *amount };
            work.push(Effect::DealDamage {
                amount: Value::Constant(amount),
                target: target.clone(),
            });
        }
        BurnEffect::DestroyAndDamageController { target, amount } => {
            let controllers: Vec<_> = referenced_objects(state, target, context)?
                .into_iter()
                .filter_map(|object_id| state.objects.get(&object_id))
                .map(|card| card.controller().clone())
                .collect();
            for controller in controllers {
                work.push(
                    BurnEffect::DamageThatPlayer {
                        amount: BurnAmount::Fixed(*amount),
                        player: Some(controller),
                    }
                    .into(),
                );
            }
            work.push(Effect::Destroy {
                target: target.clone(),
            });
        }
        BurnEffect::DeflectNextDamage => {
            let sources = damage_sources(state, context.source_id);
            if !sources.is_empty() {
                ask_source(state, context, work, completion, sources);
            }
        }
        BurnEffect::OpponentsCantGainLife => {
            let opponents: Vec<_> = state
                .living_turn_order
                .iter()
                .filter(|player_id| **player_id != context.controller)
                .cloned()
                .collect();
            state.turn_trackers.cant_gain_life.extend(opponents);
        }
        BurnEffect::Answered {
            step: BurnStep::DeflectedSource,
            chosen,
        } => {
            for target in chosen {
                if let SpellTarget::Object(source) = target {
                    state.turn_trackers.deflections.push(Deflection {
                        player: context.controller.clone(),
                        source: *source,
                        deflector: context.source_id,
                    });
                }
            }
        }
    }
    Ok(())
}

/// CR 701.20a: the top card stays where it is unless it is a land card.
fn reveal_top(state: &mut GameState, player_id: &str) {
    let top = state
        .player_zones
        .get(player_id)
        .and_then(|zones| zones.library.last().copied());
    let Some(card) = top else {
        return;
    };
    state.log_revealed(player_id, &[card]);
    let is_land = state
        .objects
        .get(&card)
        .is_some_and(|card| card.definition.card_types.contains(&CardType::Land));
    if is_land {
        state.move_object(card, ZoneType::Hand);
    }
}

/// CR 609.7: a source of damage is a permanent, a spell on the stack, or
/// the object an ability on the stack came from.
fn damage_sources(state: &GameState, deflector: ObjectId) -> Vec<ObjectId> {
    let mut sources: Vec<ObjectId> = state.battlefield.iter().copied().collect();
    for entry in state.stack.entries() {
        let source = entry.source_id();
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    sources.retain(|source| *source != deflector && state.objects.contains_key(source));
    sources
}

fn ask_source(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    sources: Vec<ObjectId>,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::Burn(BurnStep::DeflectedSource));
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: ONE_SOURCE,
            max: ONE_SOURCE,
            legal: sources.into_iter().map(SpellTarget::Object).collect(),
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: DEFLECT_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}
