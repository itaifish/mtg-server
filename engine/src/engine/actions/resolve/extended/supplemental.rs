use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::mana_payment::{can_pay_with_sources, pay_with_sources};
use crate::engine::actions::ActionError;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectAction, ObjectEpoch};
use crate::game::effect::supplemental::{PermanentChoice, SupplementalEffect};
use crate::game::effect::{Effect, PlayerSpec};
use crate::game::event::object_matches_filters;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};

use super::super::refs::{referenced_objects, referenced_players};
use super::continuation;
use super::stack_objects::casualty_copy_on_stack;

const ONE_CHOICE: u32 = 1;

fn gain_if_demon_or_devil(state: &mut GameState, controller: &str, gain: u32) {
    if state.controls_subtype(controller, &["Demon", "Devil"]) {
        state.gain_life(controller, gain);
    }
}

fn permanents_of(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
        })
        .collect()
}
const CHOOSE_PERMANENT_PROMPT: &str = "Choose a permanent you control";

pub(super) fn resolve(
    state: &mut GameState,
    effect: &SupplementalEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        SupplementalEffect::DestroyIfManaValueAtMost { target, limit } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.battlefield.contains(&object_id) && state.mana_value(object_id) <= *limit {
                    state.destroy(object_id);
                }
            }
        }
        SupplementalEffect::ChooseControlledPermanent {
            chooser,
            candidates,
            action,
        } => {
            let players = referenced_players(state, chooser, context);
            work.push(
                SupplementalEffect::ChooseControlledPermanentFor {
                    players,
                    candidates: candidates.clone(),
                    action: *action,
                }
                .into(),
            );
        }
        SupplementalEffect::ChooseControlledPermanentFor {
            players,
            candidates,
            action,
        } => choose_permanent(
            state, players, candidates, *action, context, work, completion,
        ),
        SupplementalEffect::MayPayMana { cost, then } => {
            if can_pay_with_sources(state, &context.controller, cost) {
                let pay = SupplementalEffect::PayManaThen {
                    cost: cost.clone(),
                    then: then.clone(),
                };
                let answer = AnswerContinuation::YesNo {
                    yes: vec![pay.into()],
                    no: vec![],
                };
                state.pending_decision = Some(PendingDecision {
                    player_id: context.controller.clone(),
                    kind: DecisionKind::YesNo,
                    prompt: format!("Pay {cost}?"),
                    continuation: continuation(context, work, completion, answer),
                });
            }
        }
        SupplementalEffect::AdditionalCombatPhase => {
            state.additional_combat_phases += 1;
        }
        SupplementalEffect::CreateEmblem { abilities } => {
            state.create_emblem(&context.controller, abilities.clone());
        }
        SupplementalEffect::CasualtyCopy {
            spell,
            targets,
            x,
            power,
        } => {
            casualty_copy_on_stack(state, *spell, &context.controller, targets, *x, *power);
        }
        SupplementalEffect::LilianaPiles { player } => {
            let target = referenced_players(state, player, context)
                .into_iter()
                .next();
            if let Some(target) = target {
                let permanents = permanents_of(state, &target);
                if !permanents.is_empty() {
                    let answer = AnswerContinuation::Extended(ExtendedAnswer::LilianaPiles {
                        target: target.clone(),
                    });
                    state.pending_decision = Some(PendingDecision {
                        player_id: context.controller.clone(),
                        kind: DecisionKind::ChooseObjects {
                            min: 0,
                            max: u32::try_from(permanents.len()).unwrap_or(u32::MAX),
                            legal: permanents
                                .iter()
                                .copied()
                                .map(SpellTarget::Object)
                                .collect(),
                            reveal_hidden: false,
                            allow_repeats: false,
                        },
                        prompt: "Separate the permanents into two piles. Choose the permanents for the first pile.".into(),
                        continuation: continuation(context, work, completion, answer),
                    });
                }
            }
        }
        SupplementalEffect::EachOpponentLoseLifeUnlessDiscard { amount, gain } => {
            let players: Vec<PlayerId> = referenced_players(state, &PlayerSpec::Opponent, context);
            work.push(
                SupplementalEffect::LoseLifeUnlessDiscardForEach {
                    players,
                    amount: *amount,
                    gain: *gain,
                    controller: context.controller.clone(),
                }
                .into(),
            );
        }
        SupplementalEffect::LoseLifeUnlessDiscardForEach {
            players,
            amount,
            gain,
            controller,
        } => {
            let Some((player, rest)) = players.split_first() else {
                return Ok(());
            };
            let hand_size = state
                .player_zones
                .get(player)
                .map_or(0, |zones| zones.hand.len());
            if hand_size == 0 {
                state.lose_life(player, *amount);
                gain_if_demon_or_devil(state, controller, *gain);
                work.push(
                    SupplementalEffect::LoseLifeUnlessDiscardForEach {
                        players: rest.to_vec(),
                        amount: *amount,
                        gain: *gain,
                        controller: controller.clone(),
                    }
                    .into(),
                );
                return Ok(());
            }
            let answer = ExtendedAnswer::LoseLifeUnlessDiscard {
                player: player.clone(),
                amount: *amount,
                gain: *gain,
                controller: controller.clone(),
                remaining: rest.to_vec(),
            };
            state.pending_decision = Some(PendingDecision {
                player_id: player.clone(),
                kind: DecisionKind::ChooseMode {
                    min: 1,
                    max: 1,
                    options: vec!["Discard a card".into(), format!("Lose {amount} life")],
                },
                prompt: format!("Discard a card or lose {amount} life?"),
                continuation: continuation(
                    context,
                    work,
                    completion,
                    AnswerContinuation::Extended(answer),
                ),
            });
        }
        SupplementalEffect::Ninjutsu => {
            // CR 702.49a: the card enters from its controller's hand, so a
            // card that left the hand in response stays where it is.
            let source = context.source_id;
            if state.is_in_hand(&context.controller, source) {
                put_on_battlefield(state, source, true);
                // CR 614.6, 616.1: a replacement effect put the card in
                // another zone, or the card waits in the hand for a
                // replacement choice. It attacks in neither case.
                let entered = state.battlefield.contains(&source);
                let target = state
                    .combat
                    .as_ref()
                    .and_then(|combat| combat.ninjutsu_targets.get(&source).cloned());
                match target {
                    Some(target) if entered && state.attack_target_exists(&target) => {
                        state.enter_attacking_for_ninjutsu(source);
                    }
                    _ => {
                        if let Some(combat) = state.combat.as_mut() {
                            combat.ninjutsu_targets.remove(&source);
                        }
                    }
                }
            }
        }
        SupplementalEffect::PayManaThen { cost, then } => {
            if pay_with_sources(state, &context.controller, cost).is_ok() {
                work.push(then.clone());
            }
        }
    }
    Ok(())
}

/// The first player of `players` chooses, and the rest wait on the work
/// stack. A player with one candidate has no choice to make.
fn choose_permanent(
    state: &mut GameState,
    players: &[PlayerId],
    candidates: &PermanentChoice,
    action: ObjectAction,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    let Some((player_id, rest)) = players.split_first() else {
        return;
    };
    if !rest.is_empty() {
        work.push(
            SupplementalEffect::ChooseControlledPermanentFor {
                players: rest.to_vec(),
                candidates: candidates.clone(),
                action,
            }
            .into(),
        );
    }
    let mut candidates: Vec<ObjectEpoch> = permanent_candidates(state, player_id, candidates)
        .into_iter()
        .filter_map(|object_id| state.object_epoch(object_id))
        .collect();
    if candidates.len() <= ONE_CHOICE as usize {
        work.extend(candidates.pop().map(|object| {
            Effect::from(ExtendedEffect::OnObjects {
                objects: vec![object],
                action,
            })
        }));
        return;
    }
    let legal = candidates
        .iter()
        .map(|object| SpellTarget::Object(object.object_id))
        .collect();
    let answer =
        AnswerContinuation::Extended(ExtendedAnswer::OnChosenPermanent { action, candidates });
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.clone(),
        kind: DecisionKind::ChooseObjects {
            min: ONE_CHOICE,
            max: ONE_CHOICE,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: CHOOSE_PERMANENT_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

fn permanent_candidates(
    state: &GameState,
    player_id: &str,
    candidates: &PermanentChoice,
) -> Vec<ObjectId> {
    let controlled = |filters| {
        state
            .battlefield
            .iter()
            .copied()
            .filter(|object_id| {
                state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == player_id)
                    && object_matches_filters(state, *object_id, filters)
            })
            .collect::<Vec<ObjectId>>()
    };
    match candidates {
        PermanentChoice::Matching(filters) => controlled(filters),
        PermanentChoice::GreatestManaValue(filters) => {
            let matching = controlled(filters);
            let greatest = matching
                .iter()
                .map(|object_id| state.mana_value(*object_id))
                .max();
            matching
                .into_iter()
                .filter(|object_id| Some(state.mana_value(*object_id)) == greatest)
                .collect()
        }
    }
}
