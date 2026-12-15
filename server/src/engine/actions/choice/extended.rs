use crate::engine::actions::cast::answer_cast_choice;
use crate::engine::actions::legality::illegal;
use crate::engine::actions::resolve::deck::{continue_type_cull, finish_discard_then_draw};
use crate::engine::actions::ActionError;
use rand::seq::SliceRandom;

use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

use super::{
    finish_decision, object_targets, resume_continuation, resume_with_effects, WRONG_CONTINUATION,
};

const NOT_ENOUGH_ENERGY: &str = "not enough {E} to pay";

pub(super) fn apply(
    state: &mut GameState,
    extended: ExtendedAnswer,
    answer: DecisionAnswer,
    mut continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    match (extended, answer) {
        (ExtendedAnswer::PayEnergy { then }, DecisionAnswer::Number(amount)) => {
            if !state.pay_energy(&decision.player_id, amount) {
                return Err(illegal(NOT_ENOUGH_ENERGY));
            }
            // CR 107.3: the effect that follows reads the amount as X.
            continuation.context.x = amount;
            state.pending_decision = None;
            resume_with_effects(state, continuation, decision, vec![*then])
        }
        (ExtendedAnswer::MoveChosen { destination }, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            for object_id in objects {
                state.move_object(object_id, destination);
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::PutOnBottom, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            put_on_bottom(state, &objects);
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::WishForArtifact, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            for object_id in objects {
                if !state.move_sideboard_to_hand(&decision.player_id, object_id)
                    && state.exile.contains(&object_id)
                {
                    state.move_object(object_id, crate::game::zone::ZoneType::Hand);
                }
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::DevourerKeep { cards, player }, DecisionAnswer::Objects(targets)) => {
            let chosen = object_targets(&targets)?;
            state.pending_decision = None;
            for object_id in &cards {
                if !state
                    .player_zones
                    .get(&player)
                    .is_some_and(|zones| zones.library.contains(object_id))
                {
                    continue;
                }
                if chosen.contains(object_id) {
                    if let Some(zones) = state.player_zones.get_mut(&player) {
                        zones.library.retain(|id| id != object_id);
                        zones.library.push(*object_id);
                    }
                } else {
                    state.move_object(*object_id, crate::game::zone::ZoneType::Exile);
                }
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::ChooseBasicLands { types }, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            if !assign_basic_types(state, &objects, &types, &mut vec![]) {
                return Err(illegal(WRONG_CONTINUATION));
            }
            state.pending_decision = None;
            for object_id in objects {
                state.send_to_graveyard(object_id);
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::NameChoice { purpose, names }, DecisionAnswer::Modes(indices)) => {
            let index = indices.first().copied().unwrap_or(0) as usize;
            let Some(name) = names.get(index).cloned() else {
                return Err(illegal(WRONG_CONTINUATION));
            };
            match purpose {
                NameChoicePurpose::DisruptorFlute => {
                    if let Some(source) = state.objects.get_mut(&continuation.context.source_id) {
                        source.add_counters(
                            crate::game::counter::CounterType::Named(format!(
                                "{}{}",
                                crate::game::ability::CARD_NAME_COUNTER_PREFIX,
                                name
                            )),
                            1,
                        );
                    }
                    state.pending_decision = None;
                    resume_continuation(state, continuation, decision)
                }
                NameChoicePurpose::StoneBrain { player } => {
                    let cards = cards_named_in_zones(state, &player, &name);
                    if cards.len() > 4 {
                        let legal = cards
                            .into_iter()
                            .map(crate::game::stack::SpellTarget::Object)
                            .collect();
                        state.pending_decision = Some(PendingDecision {
                            player_id: decision.player_id.clone(),
                            kind: DecisionKind::ChooseObjects {
                                min: 0,
                                max: 4,
                                legal,
                                reveal_hidden: true,
                                allow_repeats: false,
                            },
                            prompt: format!("Exile up to four cards named {name}"),
                            continuation: Continuation {
                                answer: AnswerContinuation::Extended(
                                    ExtendedAnswer::StoneBrainExile {
                                        player: player.clone(),
                                    },
                                ),
                                ..continuation
                            },
                        });
                        return Ok(());
                    }
                    state.pending_decision = None;
                    let drawn = exile_named(state, &cards, &player);
                    for _ in 0..drawn {
                        state.draw_card(&player);
                    }
                    resume_continuation(state, continuation, decision)
                }
            }
        }
        (ExtendedAnswer::StoneBrainExile { player }, DecisionAnswer::Objects(targets)) => {
            let objects = object_targets(&targets)?;
            state.pending_decision = None;
            let drawn = exile_named(state, &objects, &player);
            for _ in 0..drawn {
                state.draw_card(&player);
            }
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::Cast { request, choice }, answer) => {
            state.pending_decision = None;
            match answer_cast_choice(state, &decision.player_id, *request, choice, answer) {
                Ok(_) => finish_decision(state),
                // CR 730.1: a cast that turns out to be illegal is undone.
                // Nothing was paid, so the cast is dropped.
                Err(ActionError::Illegal(reason)) => {
                    tracing::info!(player_id = decision.player_id, reason, "cast abandoned");
                    state.pending_decision = None;
                    finish_decision(state)
                }
                Err(error) => {
                    state.pending_decision = Some(decision);
                    Err(error)
                }
            }
        }
        (ExtendedAnswer::DiscardThenDraw { draw, token, .. }, DecisionAnswer::Objects(targets)) => {
            let discarded = object_targets(&targets)?;
            state.pending_decision = None;
            finish_discard_then_draw(
                state,
                &continuation.context,
                &discarded,
                draw,
                token.map(|token| *token),
            );
            finish_decision(state)
        }
        (
            ExtendedAnswer::TypeCull {
                opponent,
                remaining_opponents,
                kept,
                stage,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            let chosen = object_targets(&targets)?
                .first()
                .copied()
                .ok_or_else(|| illegal(WRONG_CONTINUATION))?;
            state.pending_decision = None;
            continue_type_cull(
                state,
                &continuation.context,
                opponent,
                remaining_opponents,
                kept,
                stage,
                chosen,
                &continuation.remaining,
                &continuation.completion,
            )?;
            finish_decision(state)
        }
        _ => Err(illegal(WRONG_CONTINUATION)),
    }
}

/// CR 701.22a: the cards go to the bottom of the library they are in. The
/// bottom is the first element.
fn put_on_bottom(state: &mut GameState, objects: &[ObjectId]) {
    for zones in state.player_zones.values_mut() {
        for object_id in objects {
            if let Some(position) = zones.library.iter().position(|card| card == object_id) {
                zones.library.remove(position);
                zones.library.insert(0, *object_id);
            }
        }
    }
}

fn cards_named_in_zones(state: &GameState, player: &str, name: &str) -> Vec<ObjectId> {
    let mut cards = Vec::new();
    if let Some(zones) = state.player_zones.get(player) {
        cards.extend(zones.hand.iter().copied());
        cards.extend(zones.library.iter().copied());
        cards.extend(zones.graveyard.iter().copied());
    }
    cards.retain(|id| {
        state
            .objects
            .get(id)
            .is_some_and(|card| card.definition.name.eq_ignore_ascii_case(name))
    });
    cards
}

/// Exiles the cards, shuffles that player's library, and returns how many
/// cards came from the player's hand.
fn exile_named(state: &mut GameState, cards: &[ObjectId], player: &str) -> u32 {
    let mut from_hand = 0;
    for object_id in cards {
        if state.is_in_hand(player, *object_id) {
            from_hand += 1;
        }
        state.move_object(*object_id, crate::game::zone::ZoneType::Exile);
    }
    if let Some(zones) = state.player_zones.get_mut(player) {
        zones.library.shuffle(&mut state.rng);
    }
    from_hand
}

/// CR 205.3i: assign each chosen land a different basic land type it has.
fn assign_basic_types(
    state: &GameState,
    objects: &[ObjectId],
    types: &[String],
    used: &mut Vec<String>,
) -> bool {
    if objects.is_empty() {
        return types.iter().all(|land_type| used.contains(land_type));
    }
    let Some(card) = state.effective_card(objects[0]) else {
        return false;
    };
    for land_type in &card.subtypes {
        if types.contains(land_type) && !used.contains(land_type) {
            used.push(land_type.clone());
            if assign_basic_types(state, &objects[1..], types, used) {
                return true;
            }
            used.pop();
        }
    }
    false
}
