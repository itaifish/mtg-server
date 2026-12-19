use rand::seq::SliceRandom;

use crate::engine::actions::cast::{answer_cast_choice, CastProgress};
use crate::engine::actions::etb::{apply_copy_exception, copiable_definition};
use crate::engine::actions::legality::illegal;
use crate::engine::actions::resolve::basic_lands::{ask_basic_land, destroy_chosen};
use crate::engine::actions::resolve::deck::{
    continue_type_cull, finish_discard_then_draw, TypeCull,
};
use crate::engine::actions::resolve::set_copy_targets;
use crate::engine::actions::ActionError;
use crate::game::ability::{
    chosen_color_counter, chosen_creature_type_counter, chosen_name_counter, COLORS,
};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::continuous::chosen_number_counter;
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::belcher::BelcherEffect;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::burn::BurnEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use crate::game::effect::extended::{ExtendedEffect, ObjectEpoch};
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::reanimator::ReanimatorEffect;
use crate::game::effect::supplemental::SupplementalEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::Effect;
use crate::game::event::{CopyException, PendingTrigger};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

use super::{
    enter_after_choice, finish_decision, object_targets, resume_continuation, resume_with_effects,
    WaitingEntry, WRONG_CONTINUATION,
};

const NOT_ENOUGH_ENERGY: &str = "not enough {E} to pay";
const NO_COLOR_CHOSEN: &str = "choose one of the five colors";
const NO_CREATURE_TYPE_CHOSEN: &str = "choose one of the offered creature types";
/// Stone Brain exiles up to four cards with the chosen name.
const STONE_BRAIN_MAX: u32 = 4;

pub(super) fn apply(
    state: &mut GameState,
    extended: ExtendedAnswer,
    answer: DecisionAnswer,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    match (extended, answer) {
        (ExtendedAnswer::PayEnergy { then }, DecisionAnswer::Number(amount)) => {
            pay_energy(state, *then, amount, continuation, decision)
        }
        (
            ExtendedAnswer::MoveChosen { destination }
            | ExtendedAnswer::MoveChosenFromRevealed { destination, .. },
            DecisionAnswer::Objects(targets),
        ) => {
            let act = |state: &mut GameState, objects| move_all(state, objects, destination);
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::TakeRevealed, DecisionAnswer::Objects(targets)) => {
            let player_id = decision.player_id.clone();
            let act = |state: &mut GameState, objects: Vec<ObjectId>| {
                state.log_revealed_and_taken(&player_id, &objects);
                move_all(state, objects, ZoneType::Hand);
            };
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::PutOnBottom, DecisionAnswer::Objects(targets)) => {
            let act =
                |state: &mut GameState, objects: Vec<ObjectId>| put_on_bottom(state, &objects);
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::DividedDamage { amount }, DecisionAnswer::Objects(targets)) => {
            let source_id = continuation.context.source_id;
            state.pending_decision = None;
            state.deal_divided_damage(source_id, amount, &targets);
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::BottomFromHand, DecisionAnswer::Objects(targets)) => {
            let act = |state: &mut GameState, objects: Vec<ObjectId>| {
                move_all(state, objects.clone(), ZoneType::Library);
                put_on_bottom(state, &objects);
            };
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::WishForArtifact, DecisionAnswer::Objects(targets)) => {
            let player_id = decision.player_id.clone();
            let act = |state: &mut GameState, objects| wish(state, &player_id, objects);
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::DevourerKeep { cards, player }, DecisionAnswer::Objects(targets)) => {
            let act = |state: &mut GameState, chosen: Vec<ObjectId>| {
                devourer_keep(state, &cards, &player, &chosen);
            };
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::ChooseBasicLands { types, chosen }, DecisionAnswer::Objects(targets)) => {
            choose_basic_land(state, &types, chosen, &targets, continuation, decision)
        }
        (ExtendedAnswer::NameChoice { purpose, names }, DecisionAnswer::Modes(indices)) => {
            name_choice(state, purpose, &names, &indices, continuation, decision)
        }
        (
            ExtendedAnswer::NumberAsEnters {
                object_id,
                tapped,
                then,
            },
            DecisionAnswer::Number(number),
        ) => {
            state.pending_decision = None;
            let entry = WaitingEntry {
                object_id,
                tapped,
                then: then.map(|then| *then),
            };
            enter_after_choice(state, entry, decision, |state| {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.add_counters(chosen_number_counter(number), 1);
                }
            })
        }
        (
            ExtendedAnswer::ColorAsEnters {
                object_id,
                tapped,
                then,
            },
            DecisionAnswer::Modes(indices),
        ) => {
            let color = indices
                .first()
                .and_then(|index| COLORS.get(*index as usize))
                .copied()
                .ok_or_else(|| illegal(NO_COLOR_CHOSEN))?;
            state.pending_decision = None;
            let entry = WaitingEntry {
                object_id,
                tapped,
                then: then.map(|then| *then),
            };
            enter_after_choice(state, entry, decision, |state| {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.add_counters(chosen_color_counter(color), 1);
                }
            })
        }
        (
            ExtendedAnswer::CreatureTypeAsEnters {
                object_id,
                options,
                tapped,
                then,
            },
            DecisionAnswer::Modes(indices),
        ) => {
            let creature_type = indices
                .first()
                .and_then(|index| options.get(*index as usize))
                .cloned()
                .ok_or_else(|| illegal(NO_CREATURE_TYPE_CHOSEN))?;
            state.pending_decision = None;
            let entry = WaitingEntry {
                object_id,
                tapped,
                then: then.map(|then| *then),
            };
            enter_after_choice(state, entry, decision, |state| {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.add_counters(chosen_creature_type_counter(&creature_type), 1);
                }
            })
        }
        (
            ExtendedAnswer::CopyAsEnters {
                object_id,
                options,
                extra_subtypes,
                tapped,
                then,
                except,
            },
            DecisionAnswer::Modes(indices),
        ) => {
            state.pending_decision = None;
            let copied = indices
                .first()
                .and_then(|index| options.get(*index as usize))
                .copied();
            if let Some(except) = except {
                copy_creature_card(state, object_id, copied, &except);
                let entry = WaitingEntry {
                    object_id,
                    tapped,
                    then: then.map(|then| *then),
                };
                return enter_after_choice(state, entry, decision, |_| {});
            }
            // The copy enters tapped, so the replacement effects of the
            // copied land that only decide whether it enters tapped are not
            // asked again. Its enters triggers see the copy. A land that
            // copies nothing keeps the tapped of the effect that put it
            // onto the battlefield (CR 110.5b).
            let copiable =
                copied.and_then(|copied| copiable_definition(state, copied, &extra_subtypes));
            let tapped = tapped || copiable.is_some();
            if let (Some(copiable), Some(card)) = (copiable, state.objects.get_mut(&object_id)) {
                card.become_copy(copiable);
            }
            let entry = WaitingEntry {
                object_id,
                tapped,
                then: then.map(|then| *then),
            };
            enter_after_choice(state, entry, decision, |_| {})
        }
        (
            ExtendedAnswer::CopyCastTarget {
                card_id,
                targets: mut chosen,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            chosen.extend(targets);
            state.pending_decision = None;
            let cast = ControlEffect::CastImprintedCopy {
                card_id,
                targets: chosen,
            };
            resume_with_effects(state, continuation, decision, vec![cast.into()])
        }
        (
            ExtendedAnswer::FreeCastTarget {
                card_id,
                targets: mut chosen,
                mana_value_below,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            chosen.extend(targets);
            state.pending_decision = None;
            let cast = BlinkEffect::CastExiledFree {
                card_id,
                targets: chosen,
                mana_value_below,
            };
            resume_with_effects(state, continuation, decision, vec![cast.into()])
        }
        (
            ExtendedAnswer::PaidCopyCastTarget {
                card,
                targets: mut chosen,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            chosen.extend(targets);
            state.pending_decision = None;
            let cast = PonzaEffect::CastCopyOf {
                card,
                targets: chosen,
            };
            resume_with_effects(state, continuation, decision, vec![cast.into()])
        }
        (ExtendedAnswer::CopyTargets { copy_id }, DecisionAnswer::Objects(targets)) => {
            state.pending_decision = None;
            set_copy_targets(state, copy_id, targets);
            resume_continuation(state, continuation, decision)
        }
        (ExtendedAnswer::LilianaPiles { target }, DecisionAnswer::Objects(targets)) => {
            liliana_split(state, &target, &targets, continuation, decision)
        }
        (
            ExtendedAnswer::LilianaPile {
                target,
                pile_a,
                pile_b,
            },
            DecisionAnswer::Modes(indices),
        ) => {
            let pile = if indices.first().copied().unwrap_or(0) == 0 {
                pile_a
            } else {
                pile_b
            };
            for object in pile {
                if state.is_at_epoch(&object) {
                    state.sacrifice(&target, object.object_id);
                }
            }
            state.pending_decision = None;
            finish_decision(state)
        }
        (
            ExtendedAnswer::LoseLifeUnlessDiscard {
                player,
                amount,
                gain,
                controller,
                remaining,
            },
            DecisionAnswer::Modes(indices),
        ) => {
            let discards = indices.first().copied().unwrap_or(1) == 0;
            if !discards {
                state.pending_decision = None;
                state.lose_life(&player, amount);
                if state.controls_subtype(&controller, &["Demon", "Devil"]) {
                    state.gain_life(&controller, gain);
                }
                let effect: Effect = SupplementalEffect::LoseLifeUnlessDiscardForEach {
                    players: remaining,
                    amount,
                    gain,
                    controller,
                }
                .into();
                return resume_with_effects(state, continuation, decision, vec![effect]);
            }
            let legal = state
                .player_zones
                .get(&player)
                .map(|zones| {
                    zones
                        .hand
                        .iter()
                        .copied()
                        .map(SpellTarget::Object)
                        .collect()
                })
                .unwrap_or_default();
            let answer = AnswerContinuation::Extended(ExtendedAnswer::DiscardPlayerCard {
                player: player.clone(),
                amount,
                gain,
                controller,
                remaining,
            });
            state.pending_decision = Some(PendingDecision {
                player_id: player,
                kind: DecisionKind::ChooseObjects {
                    min: 1,
                    max: 1,
                    legal,
                    reveal_hidden: false,
                    allow_repeats: false,
                },
                prompt: "Discard a card.".into(),
                continuation: Continuation::new(
                    continuation.context.clone(),
                    continuation.remaining.clone(),
                    continuation.completion.clone(),
                    answer,
                ),
            });
            Ok(())
        }
        (
            ExtendedAnswer::DiscardPlayerCard {
                player,
                amount,
                gain,
                controller,
                remaining,
            },
            DecisionAnswer::Objects(targets),
        ) => {
            state.pending_decision = None;
            for target in targets {
                if let SpellTarget::Object(object_id) = target {
                    if state.is_in_hand(&player, object_id) {
                        state.move_object(object_id, ZoneType::Graveyard);
                    }
                }
            }
            if state.controls_subtype(&controller, &["Demon", "Devil"]) {
                state.gain_life(&controller, gain);
            }
            let effect: Effect = SupplementalEffect::LoseLifeUnlessDiscardForEach {
                players: remaining,
                amount,
                gain,
                controller,
            }
            .into();
            resume_with_effects(state, continuation, decision, vec![effect])
        }
        (
            ExtendedAnswer::OnChosenPermanent { action, candidates },
            DecisionAnswer::Objects(targets),
        ) => {
            let chosen = object_targets(&targets)?;
            let objects = candidates
                .into_iter()
                .filter(|object| chosen.contains(&object.object_id))
                .collect();
            state.pending_decision = None;
            let act = ExtendedEffect::OnObjects { objects, action };
            resume_with_effects(state, continuation, decision, vec![act.into()])
        }
        (ExtendedAnswer::StoneBrainExile { player }, DecisionAnswer::Objects(targets)) => {
            let act = |state: &mut GameState, objects: Vec<ObjectId>| {
                exile_named_and_draw(state, &objects, &player);
            };
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::Toolbox(step), DecisionAnswer::Objects(chosen)) => {
            state.pending_decision = None;
            let answered = ToolboxEffect::Answered { step, chosen };
            resume_with_effects(state, continuation, decision, vec![answered.into()])
        }
        (ExtendedAnswer::Allosaurus(step), DecisionAnswer::Objects(chosen)) => {
            state.pending_decision = None;
            let answered = AllosaurusEffect::Answered { step, chosen };
            resume_with_effects(state, continuation, decision, vec![answered.into()])
        }
        (ExtendedAnswer::Belcher(step), DecisionAnswer::Objects(chosen)) => {
            state.pending_decision = None;
            let answered = BelcherEffect::Answered { step, chosen };
            resume_with_effects(state, continuation, decision, vec![answered.into()])
        }
        (ExtendedAnswer::Burn(step), DecisionAnswer::Objects(chosen)) => {
            state.pending_decision = None;
            let answered = BurnEffect::Answered { step, chosen };
            resume_with_effects(state, continuation, decision, vec![answered.into()])
        }
        (ExtendedAnswer::Belcher(step), DecisionAnswer::Order(order)) => {
            state.pending_decision = None;
            let chosen = order.into_iter().map(SpellTarget::Object).collect();
            let answered = BelcherEffect::Answered { step, chosen };
            resume_with_effects(state, continuation, decision, vec![answered.into()])
        }
        (ExtendedAnswer::Cast { request, choice }, answer) => {
            state.pending_decision = None;
            let in_resolution = request.in_resolution;
            let card_id = request.object_id;
            let result = answer_cast_choice(state, &decision.player_id, *request, choice, answer);
            if in_resolution {
                resume_after_cast(state, result, card_id, continuation, decision)
            } else {
                finish_cast_answer(state, result, decision)
            }
        }
        (ExtendedAnswer::DiscardThenDraw { draw, token, .. }, DecisionAnswer::Objects(targets)) => {
            let discarded = object_targets(&targets)?;
            state.pending_decision = None;
            let token = token.map(|token| *token);
            finish_discard_then_draw(state, &continuation.context, &discarded, draw, token);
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
            let cull = TypeCull {
                opponent,
                remaining_opponents,
                kept,
                stage,
            };
            type_cull(state, cull, &targets, continuation)
        }
        _ => Err(illegal(WRONG_CONTINUATION)),
    }
}

/// CR 205.3i: the answer is a land of the type asked about. A land with
/// several basic land types can be the answer for each of them. Once every
/// type is answered, the chosen lands are destroyed.
fn liliana_split(
    state: &mut GameState,
    target: &PlayerId,
    chosen: &[SpellTarget],
    _continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let pile_a: Vec<ObjectEpoch> = chosen
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => state.object_epoch(*object_id),
            SpellTarget::Player(_) => None,
        })
        .filter(|object| state.is_at_epoch(object))
        .collect();
    let chosen_ids: Vec<ObjectId> = pile_a.iter().map(|object| object.object_id).collect();
    let pile_b: Vec<ObjectEpoch> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == target)
                && !chosen_ids.contains(object_id)
        })
        .filter_map(|object_id| state.object_epoch(object_id))
        .collect();
    let options = vec![
        format!("Sacrifice pile A ({} permanents)", pile_a.len()),
        format!("Sacrifice pile B ({} permanents)", pile_b.len()),
    ];
    let answer = AnswerContinuation::Extended(ExtendedAnswer::LilianaPile {
        target: target.clone(),
        pile_a,
        pile_b,
    });
    state.pending_decision = Some(PendingDecision {
        player_id: target.clone(),
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: "Choose the pile to sacrifice.".into(),
        continuation: Continuation::after(answer),
    });
    let _ = decision;
    Ok(())
}

fn choose_basic_land(
    state: &mut GameState,
    types: &[String],
    mut chosen: Vec<ObjectId>,
    targets: &[SpellTarget],
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    chosen.extend(object_targets(targets)?);
    state.pending_decision = None;
    let rest = types.get(1..).unwrap_or_default();
    let Continuation {
        context,
        remaining,
        completion,
        ..
    } = &continuation;
    match ask_basic_land(state, context, remaining, completion, rest, chosen) {
        None => finish_decision(state),
        Some(chosen) => {
            destroy_chosen(state, &chosen);
            resume_continuation(state, continuation, decision)
        }
    }
}

fn type_cull(
    state: &mut GameState,
    cull: TypeCull,
    targets: &[SpellTarget],
    continuation: Continuation,
) -> Result<(), ActionError> {
    let chosen = object_targets(targets)?
        .first()
        .copied()
        .ok_or_else(|| illegal(WRONG_CONTINUATION))?;
    state.pending_decision = None;
    continue_type_cull(
        state,
        &continuation.context,
        cull,
        chosen,
        &continuation.remaining,
        &continuation.completion,
    )?;
    finish_decision(state)
}

fn name_choice(
    state: &mut GameState,
    purpose: NameChoicePurpose,
    names: &[String],
    indices: &[u32],
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let index = indices.first().copied().unwrap_or(0) as usize;
    let Some(name) = names.get(index) else {
        return Err(illegal(WRONG_CONTINUATION));
    };
    match purpose {
        NameChoicePurpose::AsEnters {
            object_id,
            tapped,
            then,
        } => {
            state.pending_decision = None;
            let entry = WaitingEntry {
                object_id,
                tapped,
                then: then.map(|then| *then),
            };
            let counter = chosen_name_counter(name);
            enter_after_choice(state, entry, decision, |state| {
                if let Some(card) = state.objects.get_mut(&object_id) {
                    card.add_counters(counter, 1);
                }
            })
        }
        NameChoicePurpose::StoneBrain { player } => {
            stone_brain(state, &player, name, continuation, decision)
        }
    }
}

fn finish_cast_answer<T>(
    state: &mut GameState,
    result: Result<T, ActionError>,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    match result {
        Ok(_) => finish_decision(state),
        // CR 732.1: a cast that turns out to be illegal is undone.
        // Nothing was paid, so the cast is dropped.
        Err(ActionError::Illegal(reason)) => {
            tracing::info!(player_id = decision.player_id, reason, "cast abandoned");
            state.pending_decision = None;
            state.log_cast_undone(&decision.player_id, &reason);
            finish_decision(state)
        }
        Err(error) => {
            state.pending_decision = Some(decision);
            Err(error)
        }
    }
}

/// CR 608.2g: a card cast while a spell or ability resolves is cast, or
/// abandoned, and then the rest of that resolution goes on.
fn resume_after_cast(
    state: &mut GameState,
    result: Result<CastProgress, ActionError>,
    card_id: ObjectId,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let resolution = Continuation::effects(
        continuation.context,
        continuation.remaining,
        continuation.completion,
    );
    match result {
        Ok(CastProgress::AwaitsChoice) => {
            if let Some(next) = state.pending_decision.as_mut() {
                next.continuation.carry(resolution);
            }
            finish_decision(state)
        }
        Ok(CastProgress::Cast) => resume_continuation(state, resolution, decision),
        // CR 732.1: a cast that turns out to be illegal is undone, and the
        // card can't be cast this way later.
        Err(ActionError::Illegal(reason)) => {
            tracing::info!(player_id = decision.player_id, reason, "cast abandoned");
            state.pending_decision = None;
            state.log_cast_undone(&decision.player_id, &reason);
            state.revoke_free_cast(card_id);
            // CR 707.12, 704.5e: a copy that was not cast ceases to exist.
            if state.objects.get(&card_id).is_some_and(|card| card.is_copy) {
                state.remove_token(card_id);
            }
            resume_continuation(state, resolution, decision)
        }
        Err(error) => {
            state.pending_decision = Some(decision);
            Err(error)
        }
    }
}

fn pay_energy(
    state: &mut GameState,
    then: Effect,
    amount: u32,
    mut continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    if !state.pay_energy(&decision.player_id, amount) {
        return Err(illegal(NOT_ENOUGH_ENERGY));
    }
    // CR 107.3: the effect that follows reads the amount as X.
    continuation.context.x = amount;
    state.pending_decision = None;
    resume_with_effects(state, continuation, decision, vec![then])
}

/// Clears the decision, acts on the chosen objects, and resumes the
/// resolution.
fn on_chosen(
    state: &mut GameState,
    targets: &[SpellTarget],
    continuation: Continuation,
    decision: PendingDecision,
    act: impl FnOnce(&mut GameState, Vec<ObjectId>),
) -> Result<(), ActionError> {
    let objects = object_targets(targets)?;
    state.pending_decision = None;
    act(state, objects);
    resume_continuation(state, continuation, decision)
}

fn move_all(state: &mut GameState, objects: Vec<ObjectId>, destination: ZoneType) {
    for object_id in objects {
        state.move_object(object_id, destination);
    }
}

fn wish(state: &mut GameState, player_id: &str, objects: Vec<ObjectId>) {
    for object_id in objects {
        if !state.move_sideboard_to_hand(player_id, object_id) && state.exile.contains(&object_id) {
            state.move_object(object_id, ZoneType::Hand);
        }
    }
}

/// The chosen cards go back on top of the library and the rest are exiled.
fn devourer_keep(
    state: &mut GameState,
    cards: &[ObjectId],
    player: &PlayerId,
    chosen: &[ObjectId],
) {
    for object_id in cards {
        if !state
            .player_zones
            .get(player)
            .is_some_and(|zones| zones.library.contains(object_id))
        {
            continue;
        }
        if chosen.contains(object_id) {
            if let Some(zones) = state.player_zones.get_mut(player) {
                zones.library.retain(|id| id != object_id);
                zones.library.push(*object_id);
            }
        } else {
            state.move_object(*object_id, ZoneType::Exile);
        }
    }
}

/// With more cards of the name than Stone Brain exiles, the controller
/// chooses which ones.
fn stone_brain(
    state: &mut GameState,
    player: &PlayerId,
    name: &str,
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let cards = cards_named_in_zones(state, player, name);
    if cards.len() > STONE_BRAIN_MAX as usize {
        let legal = cards.into_iter().map(SpellTarget::Object).collect();
        state.pending_decision = Some(PendingDecision {
            player_id: decision.player_id.clone(),
            kind: DecisionKind::ChooseObjects {
                min: 0,
                max: STONE_BRAIN_MAX,
                legal,
                reveal_hidden: true,
                allow_repeats: false,
            },
            prompt: format!("Exile up to four cards named {name}"),
            continuation: Continuation {
                answer: AnswerContinuation::Extended(ExtendedAnswer::StoneBrainExile {
                    player: player.clone(),
                }),
                ..continuation
            },
        });
        return Ok(());
    }
    state.pending_decision = None;
    exile_named_and_draw(state, &cards, player);
    resume_continuation(state, continuation, decision)
}

/// The player draws a card for each exiled card that was in their hand.
fn exile_named_and_draw(state: &mut GameState, cards: &[ObjectId], player: &str) {
    let drawn = exile_named(state, cards, player);
    state.draw_cards(player, drawn);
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
        state.move_object(*object_id, ZoneType::Exile);
    }
    if let Some(zones) = state.player_zones.get_mut(player) {
        zones.library.shuffle(&mut state.rng);
    }
    from_hand
}

const EXILE_COPIED: &str = "Exile the card this creature entered as a copy of.";

/// CR 707.9b, 603.12: the creature becomes a copy of the chosen card with
/// the exceptions, and the reflexive trigger exiles that card.
fn copy_creature_card(
    state: &mut GameState,
    object_id: ObjectId,
    copied: Option<ObjectId>,
    except: &CopyException,
) {
    let Some(copied) = copied else {
        return;
    };
    let Some(mut copiable) = copiable_definition(state, copied, &[]) else {
        return;
    };
    apply_copy_exception(&mut copiable, except);
    let Some(card) = state.objects.get_mut(&object_id) else {
        return;
    };
    card.become_copy(copiable);
    let controller = card.controller().clone();
    let Some(card) = state.object_epoch(copied) else {
        return;
    };
    state.pending_triggers.push(PendingTrigger {
        source_id: object_id,
        controller,
        effect: ReanimatorEffect::ExileCopiedCard { card }.into(),
        needs_targets: false,
        target_optional: false,
        description: EXILE_COPIED.into(),
    });
}
