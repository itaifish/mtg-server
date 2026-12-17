use rand::seq::SliceRandom;

use crate::engine::actions::cast::{advance_cast, CastProgress};
use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::ActionError;
use crate::engine::state_based;
use crate::game::ability::IMPRINT_COUNTER_PREFIX;
use crate::game::card::{CardInstance, ObjectId, PlayerId};
use crate::game::casting::CastRequest;
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::counter::CounterType;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{bind_x, ExtendedAnswer};
use crate::game::effect::{target_requirements, Effect, Filter};
use crate::game::event::object_matches_filters;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, GameStatus, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::{object_name, object_names};
use super::super::refs::{referenced_objects, referenced_players};
use super::continuation;

const TAKE_PROMPT: &str = "You may reveal one of the cards offered and put it into your hand.";
const NOTHING_TO_TAKE_PROMPT: &str = "None of them can go to your hand.";
const NAME_SEPARATOR: &str = ", ";
const COPY_TARGET_PROMPT: &str = "Choose a target for the copy";
const NO_CARD: u32 = 0;
const ONE_CARD: u32 = 1;
const ONE_TARGET: u32 = 1;
/// CR 107.3b: X is 0 for a spell cast without paying its mana cost.
const FREE_CAST_X: u32 = 0;

/// Effects of the control decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ControlEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ControlEffect::ForTargetController {
            target,
            first,
            then,
            power_as_x,
        } => {
            let Some(object_id) = referenced_objects(state, target, context)?
                .into_iter()
                .next()
            else {
                return Ok(());
            };
            let Some(controller) = state
                .objects
                .get(&object_id)
                .map(|card| card.controller().clone())
            else {
                return Ok(());
            };
            let x = if *power_as_x {
                last_known_power(state, object_id)
            } else {
                context.x
            };
            work.push(
                ControlEffect::AsPlayer {
                    player: controller,
                    x,
                    effect: then.clone(),
                }
                .into(),
            );
            work.push((**first).clone());
        }
        // `run_work` switches the controller for these two.
        ControlEffect::AsPlayer { .. } | ControlEffect::SetController { .. } => {}
        ControlEffect::LookAtTopMayTake { count, filters } => {
            look_at_top_may_take(state, *count, filters, context, work, completion);
        }
        ControlEffect::BottomInRandomOrder { cards } => bottom_in_random_order(state, cards),
        ControlEffect::ShuffleHandAndGraveyardIntoLibrary { player } => {
            for player_id in referenced_players(state, player, context) {
                shuffle_hand_and_graveyard_into_library(state, &player_id);
            }
        }
        ControlEffect::EndTheTurnIfYours => {
            if state.active_player().id == context.controller {
                end_the_turn(state);
            }
        }
        ControlEffect::MayCastSorceriesAsFlash => {
            state.add_rule_effect(
                RuleEffectKind::MayCastSorceriesAsFlash(context.controller.clone()),
                Duration::UntilNextTurn(context.controller.clone()),
            );
        }
        ControlEffect::CastCopyOfImprinted => offer_copy(state, context, work, completion),
        ControlEffect::CastImprintedCopy { card_id, targets } => {
            cast_imprinted_copy(state, *card_id, targets, context, work, completion)?;
        }
    }
    Ok(())
}

/// CR 608.2h: the power the object has now, or 0 for one with no power.
fn last_known_power(state: &GameState, object_id: ObjectId) -> u32 {
    let power = state
        .effective_card(object_id)
        .and_then(|card| card.power)
        .unwrap_or(0);
    u32::try_from(power.max(0)).unwrap_or(u32::MAX)
}

/// CR 723.1: ends the turn.
fn end_the_turn(state: &mut GameState) {
    state.exile_stack_to_end_turn();
    // CR 723.1c: state-based actions are checked before the cleanup step
    // begins. No player gets priority for them, and no triggered ability
    // goes on the stack.
    state_based::check(state);
    // CR 104.1: a game that the check ended has no cleanup step.
    if state.status == GameStatus::InProgress {
        state.skip_to_cleanup();
    }
}

/// CR 701.20e: the player looks at every one of the cards, so the choice
/// names them all and is asked even when no card can be taken.
fn look_at_top_may_take(
    state: &mut GameState,
    count: u32,
    filters: &[Filter],
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    let top: Vec<ObjectId> = state
        .player_zones
        .get(&context.controller)
        .map(|zones| {
            zones
                .library
                .iter()
                .rev()
                .take(count as usize)
                .copied()
                .collect()
        })
        .unwrap_or_default();
    if top.is_empty() {
        return;
    }
    work.push(ControlEffect::BottomInRandomOrder { cards: top.clone() }.into());
    let legal: Vec<SpellTarget> = top
        .iter()
        .copied()
        .filter(|card| object_matches_filters(state, *card, filters))
        .map(SpellTarget::Object)
        .collect();
    let (max, outcome) = if legal.is_empty() {
        (NO_CARD, NOTHING_TO_TAKE_PROMPT)
    } else {
        (ONE_CARD, TAKE_PROMPT)
    };
    let names = object_names(state, &top).join(NAME_SEPARATOR);
    let answer = AnswerContinuation::Extended(ExtendedAnswer::MoveChosen {
        destination: ZoneType::Hand,
    });
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: NO_CARD,
            max,
            legal,
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: format!("You look at {names}. {outcome}"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// The library's bottom is its first element.
fn bottom_in_random_order(state: &mut GameState, cards: &[ObjectId]) {
    let mut cards = cards.to_vec();
    cards.shuffle(&mut state.rng);
    for zones in state.player_zones.values_mut() {
        for card in &cards {
            if let Some(position) = zones.library.iter().position(|id| id == card) {
                zones.library.remove(position);
                zones.library.insert(0, *card);
            }
        }
    }
}

fn shuffle_hand_and_graveyard_into_library(state: &mut GameState, player_id: &PlayerId) {
    let cards: Vec<ObjectId> = state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .chain(zones.graveyard.iter())
                .copied()
                .collect()
        })
        .unwrap_or_default();
    for card in cards {
        state.move_object(card, ZoneType::Library);
    }
    if let Some(zones) = state.player_zones.get_mut(player_id) {
        zones.library.shuffle(&mut state.rng);
    }
}

/// CR 207.2c (imprint): the card exiled with the permanent, while it is still in
/// exile.
fn imprinted_card(state: &GameState, source_id: ObjectId) -> Option<ObjectId> {
    state
        .objects
        .get(&source_id)?
        .counters
        .iter()
        .find_map(|entry| match &entry.counter_type {
            CounterType::Named(name) => name
                .strip_prefix(IMPRINT_COUNTER_PREFIX)
                .and_then(|id| id.parse::<ObjectId>().ok()),
            _ => None,
        })
        .filter(|card_id| state.exile.contains(card_id))
}

fn offer_copy(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let Some(card_id) = imprinted_card(state, context.source_id) else {
        return;
    };
    // CR 307.5: a player who can cast spells only when they could cast a
    // sorcery can't cast one while an ability resolves.
    if state.casts_only_as_sorcery(&context.controller) {
        return;
    }
    let name = object_name(state, card_id);
    let cast = ControlEffect::CastImprintedCopy {
        card_id,
        targets: vec![],
    };
    let answer = AnswerContinuation::YesNo {
        yes: vec![cast.into()],
        no: vec![],
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: format!("Copy {name} and cast the copy without paying its mana cost?"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 707.12: the copy is made in exile and cast from there while the
/// ability resolves. CR 601.2c: a spell with no modes gets its targets
/// here, one decision for each.
fn cast_imprinted_copy(
    state: &mut GameState,
    card_id: ObjectId,
    targets: &[SpellTarget],
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(definition) = state
        .objects
        .get(&card_id)
        .map(|card| card.definition.clone())
    else {
        return Ok(());
    };
    let controller = context.controller.clone();
    let is_modal = definition.casting.modes.is_some();
    let requirements = match (&definition.spell_effect, is_modal) {
        (Some(effect), false) => {
            let mut effect = effect.clone();
            bind_x(&mut effect, FREE_CAST_X);
            target_requirements(&effect)
        }
        _ => vec![],
    };
    if let Some(kinds) = requirements.get(targets.len()) {
        let legal: Vec<SpellTarget> = legal_targets_from(state, &controller, Some(card_id), kinds)
            .into_iter()
            .filter(|target| !targets.contains(target))
            .collect();
        if legal.is_empty() {
            return Ok(());
        }
        let answer = AnswerContinuation::Extended(ExtendedAnswer::CopyCastTarget {
            card_id,
            targets: targets.to_vec(),
        });
        state.pending_decision = Some(PendingDecision {
            player_id: controller,
            kind: DecisionKind::ChooseObjects {
                min: ONE_TARGET,
                max: ONE_TARGET,
                legal,
                reveal_hidden: false,
                allow_repeats: false,
            },
            prompt: COPY_TARGET_PROMPT.into(),
            continuation: continuation(context, work, completion, answer),
        });
        return Ok(());
    }

    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, controller.clone(), definition);
    copy.is_copy = true;
    state.objects.insert(copy_id, copy);
    state.exile.insert(copy_id);
    if let Some(object) = state.object_epoch(copy_id) {
        state.add_rule_effect(
            RuleEffectKind::MayCastFree {
                object,
                player: controller.clone(),
                mana_value_below: None,
            },
            Duration::UntilEndOfTurn,
        );
    }
    let request = CastRequest {
        object_id: copy_id,
        targets: (!is_modal).then(|| targets.to_vec()),
        asked: true,
        in_resolution: true,
        ..Default::default()
    };
    match advance_cast(state, &controller, request) {
        Ok(CastProgress::Cast) => Ok(()),
        // CR 608.2g: the rest of the resolution waits for the choices of
        // the cast.
        Ok(CastProgress::AwaitsChoice) => {
            let resolution =
                Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            if let Some(decision) = state.pending_decision.as_mut() {
                decision.continuation.carry(resolution);
            }
            Ok(())
        }
        // CR 707.12, 704.5e: a copy that can't be cast ceases to exist.
        Err(ActionError::Illegal(reason)) => {
            tracing::info!(player_id = controller, reason, "the copy was not cast");
            state.remove_token(copy_id);
            Ok(())
        }
        Err(error) => {
            state.remove_token(copy_id);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests_copy_cast;
#[cfg(test)]
mod tests_end_the_turn;
#[cfg(test)]
mod tests_look;
