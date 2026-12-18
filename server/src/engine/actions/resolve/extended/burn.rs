use std::iter;

use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::burn::{BurnAmount, BurnEffect, BurnStep};
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectRef};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{Effect, TargetSpec, Value};
use crate::game::event::DamageTarget;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    is_face_down, AnswerContinuation, DecisionKind, Deflection, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::{referenced_objects, target_object};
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
        BurnEffect::DealThatMuchDamage {
            amount,
            target,
            player,
        } => {
            if controls_each(state, target, context, player.as_ref())? {
                work.push(Effect::DealDamage {
                    amount: Value::Constant(*amount),
                    target: target.clone(),
                });
            }
        }
        BurnEffect::DamageCreatureOf {
            amount,
            creature,
            of_target,
        } => {
            let player = target_player(state, context, *of_target);
            if controls_each(state, creature, context, player.as_ref())? {
                work.push(Effect::DealDamage {
                    amount: Value::Constant(*amount),
                    target: creature.clone(),
                });
            }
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
                    let stay = state.stay_as_source(*source);
                    state.log_damage_source_chosen(&context.controller, *source, context.source_id);
                    state.turn_trackers.deflections.push(Deflection {
                        player: context.controller.clone(),
                        source: *source,
                        deflector: context.source_id,
                        chosen: stay,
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

/// CR 608.2b: whether `player` controls each object `target` names. With
/// no player to compare, every object passes.
fn controls_each(
    state: &GameState,
    target: &TargetSpec,
    context: &ResolutionContext,
    player: Option<&PlayerId>,
) -> Result<bool, ActionError> {
    let Some(player) = player else {
        return Ok(true);
    };
    Ok(referenced_objects(state, target, context)?
        .into_iter()
        .filter_map(|object_id| state.objects.get(&object_id))
        .all(|card| card.controller() == player))
}

/// "That player or that planeswalker's controller" for the target at
/// `index`. CR 608.2b: an illegal target gives no information.
fn target_player(state: &GameState, context: &ResolutionContext, index: usize) -> Option<PlayerId> {
    match context.targets.get(index)?.as_ref()? {
        SpellTarget::Player(player_id) => Some(player_id.clone()),
        SpellTarget::Object(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
    }
}

/// CR 609.7a: a source of damage is a permanent, a spell on the stack, an
/// object that an object on the stack, a waiting prevention effect or a
/// waiting delayed triggered ability refers to, or a face-up object in the
/// command zone.
fn damage_sources(state: &GameState, deflector: ObjectId) -> Vec<ObjectId> {
    let on_stack = state.stack.entries().iter().flat_map(referred_by_entry);
    let shields = state
        .turn_trackers
        .deflections
        .iter()
        .flat_map(|shield| [shield.source, shield.deflector]);
    let delayed = state
        .continuous_effects
        .delayed_triggers()
        .iter()
        .flat_map(|trigger| iter::once(trigger.source_id).chain(named_objects(&trigger.effect)));
    let in_command_zone = state.command.iter().copied().filter(|object_id| {
        state
            .objects
            .get(object_id)
            .is_some_and(|object| !is_face_down(object))
    });
    let candidates = state
        .battlefield
        .iter()
        .copied()
        .chain(on_stack)
        .chain(shields)
        .chain(delayed)
        .chain(in_command_zone);
    let mut sources = vec![];
    for source in candidates {
        let is_new = source != deflector && !sources.contains(&source);
        if is_new && state.objects.contains_key(&source) {
            sources.push(source);
        }
    }
    sources
}

/// CR 609.7a, 113.7a: the spell or the source of the ability, its targets
/// and the objects that the effect of an ability names.
fn referred_by_entry(entry: &StackEntry) -> Vec<ObjectId> {
    let targets = entry.targets.iter().cloned().filter_map(target_object);
    let named = match &entry.kind {
        StackEntryKind::Spell { .. } => vec![],
        StackEntryKind::Ability { effect, .. } => named_objects(effect),
    };
    iter::once(entry.source_id())
        .chain(targets)
        .chain(named)
        .collect()
}

/// CR 609.7a, 603.7c: the objects that the effect of an ability on the
/// stack or of a waiting delayed triggered ability names without targeting
/// them.
fn named_objects(effect: &Effect) -> Vec<ObjectId> {
    match effect {
        Effect::Sequence(effects) => effects.iter().flat_map(named_objects).collect(),
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => iter::once(then_effect)
            .chain(else_effect)
            .flat_map(|child| named_objects(child))
            .collect(),
        Effect::Extended(extended) => named_by_extended(extended),
        _ => vec![],
    }
}

fn named_by_extended(effect: &ExtendedEffect) -> Vec<ObjectId> {
    match effect {
        ExtendedEffect::OnObjects { objects, .. } => {
            objects.iter().map(|object| object.object_id).collect()
        }
        ExtendedEffect::Entry(EntryEffect::Together { effects }) => {
            effects.iter().flat_map(named_objects).collect()
        }
        ExtendedEffect::CounterSpell { spell: reference }
        | ExtendedEffect::CounterUnlessPays {
            entry: reference, ..
        }
        | ExtendedEffect::Ponza(PonzaEffect::CounterUnlessPaysLife {
            entry: reference, ..
        })
        | ExtendedEffect::Toolbox(ToolboxEffect::SacrificeAtEndOfCombat {
            creature: reference,
        })
        | ExtendedEffect::Ramp(RampEffect::UntapObject { object: reference }) => match reference {
            ObjectRef::Bound(object_id) => vec![*object_id],
            ObjectRef::Spec(_) | ObjectRef::EventObject => vec![],
        },
        ExtendedEffect::Blink(BlinkEffect::ReturnExiled { card, reward }) => iter::once(card)
            .chain(reward)
            .map(|object| object.object_id)
            .collect(),
        ExtendedEffect::Blink(BlinkEffect::ReboundCast { card })
        | ExtendedEffect::LivingEnd(LivingEndEffect::ReturnTogether { card })
        | ExtendedEffect::Reanimator(ReanimatorEffect::ExileCopiedCard { card })
        | ExtendedEffect::Ramp(RampEffect::UntapPermanent { object: card }) => vec![card.object_id],
        _ => vec![],
    }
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
