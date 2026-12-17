use rand::seq::SliceRandom;

use crate::engine::actions::etb::{enter_battlefield_under_tapped, Entry};
use crate::engine::actions::mana_payment::{can_pay_with_sources, pay_with_sources};
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ObjectAction};
use crate::game::effect::ramp::{LandDropFollowUp, RampEffect};
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::event::{DamageTarget, TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaCost};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::{referenced_objects, referenced_players};
use super::continuation;

#[cfg(test)]
mod tests_untap_epoch;

const LAND_FROM_HAND_PROMPT: &str = "You may put a land card from your hand onto the battlefield";
const SACRIFICE_LANDS_PROMPT: &str = "Sacrifice any number of lands";
const PAY_OR_LOSE_PROMPT: &str = "Pay {cost}, or lose the game?";
const EARTHBEND_RETURN: &str =
    "When this land dies or is exiled, return it to the battlefield tapped.";
const CAVE: &str = "Cave";
const GRAVEYARD_EXILE_PROMPT: &str = "Exile a card from your graveyard";
const ONE_LAND: u32 = 1;
const ONE_CARD: u32 = 1;
const EARTHBEND_BASE: i32 = 0;

/// Effects of the land ramp decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &RampEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    match effect {
        RampEffect::PutLandFromHand { tapped, follow_up } => {
            ask_land_from_hand(state, context, work, completion, *tapped, *follow_up);
        }
        RampEffect::PutChosenLand {
            object_id,
            tapped,
            follow_up,
        } => {
            let next = follow_up_effects(state, *object_id, *tapped, *follow_up);
            put_chosen_land(state, context, work, completion, *object_id, *tapped, next)?;
        }
        RampEffect::SacrificeLandsThenSearch => {
            let lands = lands_of(state, controller);
            work.push(
                RampEffect::SearchForSacrificedLands {
                    lands_before: count(lands.len()),
                }
                .into(),
            );
            ask_lands_to_sacrifice(state, context, work, completion, lands);
        }
        RampEffect::SearchForSacrificedLands { lands_before } => {
            let sacrificed = lands_before.saturating_sub(count(lands_of(state, controller).len()));
            work.push(Effect::SearchLibrary {
                filter: LibraryFilter {
                    card_types: vec![CardType::Land],
                    ..Default::default()
                },
                destination: ZoneType::Battlefield,
                count: sacrificed,
                reveal: false,
                tapped: true,
                shuffle: true,
            });
        }
        RampEffect::SearchWithManaValueAtMostX { filter } => {
            work.push(Effect::SearchLibrary {
                filter: LibraryFilter {
                    mana_value_at_most: Some(context.x),
                    ..filter.clone()
                },
                destination: ZoneType::Battlefield,
                count: ONE_CARD,
                reveal: false,
                tapped: false,
                shuffle: true,
            });
        }
        RampEffect::ShuffleSourceIntoLibrary => shuffle_into_library(state, context.source_id),
        RampEffect::PayManaOrLose { cost } => {
            ask_pay_or_lose(state, context, work, completion, cost);
        }
        RampEffect::PayManaElseLose { cost } => {
            if pay_with_sources(state, controller, cost).is_err() {
                work.push(RampEffect::LoseTheGame.into());
            }
        }
        RampEffect::LoseTheGame => {
            if let Some(player) = state.get_player_mut(controller) {
                player.lost_to_effect = true;
            }
        }
        RampEffect::DoesntUntapNextUntapStep { target } => {
            for object_id in referenced_objects(state, target, context)? {
                state.exert(object_id);
            }
        }
        RampEffect::UpToTargets { effect, .. } => work.push((**effect).clone()),
        RampEffect::DamageEachCreature { amount, flying } => {
            let creatures: Vec<ObjectId> = state
                .effective_permanents()
                .into_iter()
                .filter(|(_, card)| {
                    card.is_creature() && card.has_keyword(&Keyword::Flying) == *flying
                })
                .map(|(object_id, _)| object_id)
                .collect();
            for creature in creatures {
                state.deal_damage(
                    context.source_id,
                    DamageTarget::Object(creature),
                    *amount,
                    false,
                );
            }
        }
        RampEffect::IfColorSpent { color, effect } => {
            if color_spent(state, context.source_id, *color) {
                work.push((**effect).clone());
            }
        }
        RampEffect::Earthbend { target, counters } => {
            for object_id in referenced_objects(state, target, context)? {
                earthbend(state, controller, object_id, *counters);
            }
        }
        RampEffect::ReturnToBattlefieldTapped { object_id } => {
            return_tapped(state, context, work, completion, *object_id)?;
        }
        RampEffect::PlayerExilesGraveyardCard { player } => {
            for player_id in referenced_players(state, player, context) {
                ask_graveyard_exile(state, context, work, completion, player_id);
            }
        }
        RampEffect::ExileCard { object_id } => {
            if state.find_zone(*object_id).map(|(zone, _)| zone) == Some(ZoneType::Graveyard) {
                state.move_object(*object_id, ZoneType::Exile);
            }
        }
        // The trigger is bound to `UntapPermanent` as it triggers.
        RampEffect::UntapObject { .. } => {}
        RampEffect::UntapPermanent { object } => {
            if state.is_at_epoch(object) {
                state.untap_permanent(object.object_id);
            }
        }
        RampEffect::CopyTargetSpell { target } => {
            for spell in referenced_objects(state, target, context)? {
                if let Some(entry) = state.stack.entry(spell) {
                    work.push(
                        ExtendedEffect::CopySpell {
                            spell,
                            copies: 1,
                            targets: entry.targets.clone(),
                            x: entry.x,
                        }
                        .into(),
                    );
                }
            }
        }
    }
    Ok(())
}

fn count(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

fn lands_of(state: &GameState, controller: &PlayerId) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == controller)
        })
        .filter(|object_id| is_land(state, *object_id))
        .collect()
}

fn is_land(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Land))
}

fn name_of(state: &GameState, object_id: ObjectId) -> String {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_default()
}

/// CR 305.4: putting a land onto the battlefield is not playing it, so it
/// does not use the land play for the turn.
fn ask_land_from_hand(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    tapped: bool,
    follow_up: LandDropFollowUp,
) {
    let hand: Vec<ObjectId> = state
        .player_zones
        .get(&context.controller)
        .map(|zones| zones.hand.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|object_id| is_land(state, *object_id))
        .collect();
    if hand.is_empty() {
        return;
    }
    let labels = hand.iter().map(|card| name_of(state, *card)).collect();
    let options = hand
        .iter()
        .map(|object_id| {
            RampEffect::PutChosenLand {
                object_id: *object_id,
                tapped,
                follow_up,
            }
            .into()
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: 0,
            max: ONE_LAND,
            options: labels,
        },
        prompt: LAND_FROM_HAND_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

/// `next` resolves after the land enters, including when the land waits
/// on a decision of its controller as it enters.
fn put_chosen_land(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
    object_id: ObjectId,
    tapped: bool,
    next: Vec<Effect>,
) -> Result<(), ActionError> {
    if !state.is_in_hand(&context.controller, object_id) {
        return Ok(());
    }
    let mut after = work.clone();
    after.extend(next.iter().cloned());
    let resume = Continuation::effects(context.clone(), after, completion.clone());
    let entry = enter_battlefield_under_tapped(
        state,
        object_id,
        &context.controller,
        Some(resume),
        tapped,
    )?;
    if entry == Entry::Entered {
        work.extend(next);
    }
    Ok(())
}

fn follow_up_effects(
    state: &GameState,
    object_id: ObjectId,
    tapped: bool,
    follow_up: LandDropFollowUp,
) -> Vec<Effect> {
    match follow_up {
        LandDropFollowUp::Nothing => vec![],
        LandDropFollowUp::DrawAndRepeat => vec![
            RampEffect::PutLandFromHand { tapped, follow_up }.into(),
            Effect::DrawCards {
                count: Value::Constant(ONE_CARD),
                player: PlayerSpec::Controller,
            },
        ],
        LandDropFollowUp::GainLifeIfCave(life) => {
            let is_cave = state.objects.get(&object_id).is_some_and(|card| {
                card.definition
                    .subtypes
                    .iter()
                    .any(|subtype| subtype == CAVE)
            });
            if is_cave {
                vec![Effect::GainLife {
                    amount: Value::Constant(life),
                    player: PlayerSpec::Controller,
                }]
            } else {
                vec![]
            }
        }
    }
}

fn ask_lands_to_sacrifice(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    lands: Vec<ObjectId>,
) {
    if lands.is_empty() {
        return;
    }
    let labels = lands.iter().map(|land| name_of(state, *land)).collect();
    let options = lands
        .iter()
        .filter_map(|land| state.object_epoch(*land))
        .map(|object| {
            ExtendedEffect::OnObjects {
                objects: vec![object],
                action: ObjectAction::Sacrifice,
            }
            .into()
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: 0,
            max: count(lands.len()),
            options: labels,
        },
        prompt: SACRIFICE_LANDS_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

/// CR 608.2n: a spell that its effect shuffled into the library does not
/// go to the graveyard as it finishes resolving.
fn shuffle_into_library(state: &mut GameState, object_id: ObjectId) {
    let Some(owner) = state.objects.get(&object_id).map(|card| card.owner.clone()) else {
        return;
    };
    state.move_object(object_id, ZoneType::Library);
    if let Some(zones) = state.player_zones.get_mut(&owner) {
        zones.library.shuffle(&mut state.rng);
    }
}

/// CR 119.4, 104.3e: a player who cannot pay loses without being asked.
fn ask_pay_or_lose(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
    cost: &ManaCost,
) {
    if !can_pay_with_sources(state, &context.controller, cost) {
        work.push(RampEffect::LoseTheGame.into());
        return;
    }
    let answer = AnswerContinuation::YesNo {
        yes: vec![RampEffect::PayManaElseLose { cost: cost.clone() }.into()],
        no: vec![RampEffect::LoseTheGame.into()],
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: PAY_OR_LOSE_PROMPT.replace("{cost}", &cost.to_string()),
        continuation: continuation(context, work, completion, answer),
    });
}

fn color_spent(state: &GameState, spell: ObjectId, color: Color) -> bool {
    state
        .cast_record(spell)
        .is_some_and(|record| record.colors_spent.contains(&color))
}

/// Earthbend (CR 701.65): the land becomes a 0/0 creature with haste that is
/// still a land, gets the counters, and comes back tapped when it dies or
/// is exiled.
fn earthbend(state: &mut GameState, controller: &PlayerId, object_id: ObjectId, counters: u32) {
    if !is_land(state, object_id) {
        return;
    }
    let lasting = [
        (
            Layer::Type,
            Modification::AddTypes {
                card_types: vec![CardType::Creature],
                subtypes: vec![],
                supertypes: vec![],
            },
        ),
        (Layer::Ability, Modification::AddKeyword(Keyword::Haste)),
        (
            Layer::PowerToughnessB,
            Modification::SetPT {
                power: EARTHBEND_BASE,
                toughness: EARTHBEND_BASE,
            },
        ),
    ];
    for (layer, modification) in lasting {
        state.add_continuous_effect(ContinuousEffect::new(
            object_id,
            layer,
            Duration::Indefinite,
            AffectedSelector::Object(object_id),
            modification,
        ));
    }
    state.put_counters(object_id, CounterType::plus_one_plus_one(), counters);
    state.continuous_effects.add_delayed_trigger(
        object_id,
        controller.clone(),
        TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::IsSelf],
        RampEffect::ReturnToBattlefieldTapped { object_id }.into(),
        EARTHBEND_RETURN,
    );
}

/// The card comes back only from the graveyard or exile.
fn return_tapped(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    let in_graveyard_or_exile = matches!(
        state.find_zone(object_id).map(|(zone, _)| zone),
        Some(ZoneType::Graveyard | ZoneType::Exile)
    );
    if !in_graveyard_or_exile {
        return Ok(());
    }
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    enter_battlefield_under_tapped(state, object_id, &context.controller, Some(resume), true)?;
    Ok(())
}

fn ask_graveyard_exile(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    player_id: PlayerId,
) {
    let graveyard = state
        .player_zones
        .get(&player_id)
        .map(|zones| zones.graveyard.clone())
        .unwrap_or_default();
    if graveyard.is_empty() {
        return;
    }
    let labels = graveyard.iter().map(|card| name_of(state, *card)).collect();
    let options = graveyard
        .iter()
        .map(|object_id| {
            RampEffect::ExileCard {
                object_id: *object_id,
            }
            .into()
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: ONE_CARD,
            max: ONE_CARD,
            options: labels,
        },
        prompt: GRAVEYARD_EXILE_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}
