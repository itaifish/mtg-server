use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedEffect, ExtendedValue};
use crate::game::effect::{Effect, PlayerSpec, SearchState};
use crate::game::state::{
    AnswerContinuation, Continuation, GameState, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::deck;
use super::entry;
use super::refs::{eval_value, referenced_objects};
use super::search::search_step;

mod allosaurus;
mod belcher;
mod blink;
mod burn;
mod choices;
mod combo;
mod control;
mod domain;
mod eldrazi;
mod esper;
mod lasting;
mod living_end;
mod mobilize;
mod payment;
mod players;
mod ponza;
mod ramp;
mod reanimator;
mod removal;
mod stack_objects;
mod supplemental;
mod tempo;
mod toolbox;
mod valakut;

pub(crate) use stack_objects::set_copy_targets;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::Continuous { .. }
        | ExtendedEffect::DelayedTrigger { .. }
        | ExtendedEffect::AnimateArtifact { .. } => lasting::resolve(state, effect, context),
        ExtendedEffect::MayPay { .. }
        | ExtendedEffect::PayAndTrigger { .. }
        | ExtendedEffect::PayAnyAmountOfEnergy { .. } => {
            payment::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::DamagePlayers { .. }
        | ExtendedEffect::ExileGraveyard { .. }
        | ExtendedEffect::ExileTopOfLibrary { .. }
        | ExtendedEffect::PlayerCantCastSpells { .. }
        | ExtendedEffect::CreaturesCantAttack => players::resolve(state, effect, context),
        ExtendedEffect::Mobilize { count } => {
            mobilize::mobilize(state, context, *count);
            Ok(())
        }
        ExtendedEffect::NoMaximumHandSize { .. } => players::resolve(state, effect, context),
        ExtendedEffect::ChooseModes { .. }
        | ExtendedEffect::Scry { .. }
        | ExtendedEffect::ChooseFromHand { .. }
        | ExtendedEffect::WishForArtifact
        | ExtendedEffect::DevourerUpkeep
        | ExtendedEffect::ExileNamedCards { .. }
        | ExtendedEffect::PutSpellOnLibrary { .. }
        | ExtendedEffect::PutObjectOnLibrary { .. } => {
            choices::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Sacrifice { .. }
        | ExtendedEffect::CounterSpell { .. }
        | ExtendedEffect::CounterSpellExiling { .. }
        | ExtendedEffect::ExileGraveyardCard { .. }
        | ExtendedEffect::DrownInTheLoch { .. }
        | ExtendedEffect::ModifyPowerToughnessByX { .. }
        | ExtendedEffect::ContinuousUntilNextTurn { .. }
        | ExtendedEffect::ExileIfManaValueAtMost { .. }
        | ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { .. }
        | ExtendedEffect::DestroyOneBasicLandOfEachType
        | ExtendedEffect::OnObjects { .. }
        | ExtendedEffect::ReturnSourceToHand { .. } => {
            removal::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::CopySpell { .. }
        | ExtendedEffect::CounterUnlessPays { .. }
        | ExtendedEffect::PayOrCounter { .. } => {
            stack_objects::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Regenerate { .. } => {
            removal::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Attach { target } => {
            for object_id in referenced_objects(state, target, context)? {
                state.attach(context.source_id, object_id);
            }
            Ok(())
        }
        ExtendedEffect::MayCastFromGraveyard { .. } => lasting::resolve(state, effect, context),
        ExtendedEffect::LookAtTopOfLibrary { .. } => {
            choices::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            let kicked = state
                .cast_record(context.source_id)
                .is_some_and(|record| record.was_kicked());
            if kicked {
                work.push(then.clone());
            } else if let Some(otherwise) = otherwise {
                work.push(otherwise.clone());
            }
            Ok(())
        }
        ExtendedEffect::DeclareTarget { .. } => Ok(()),
        ExtendedEffect::Supplemental(effect) => {
            supplemental::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Control(effect) => {
            control::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Tempo(effect) => tempo::resolve(state, effect, context, work, completion),
        ExtendedEffect::Blink(effect) => blink::resolve(state, effect, context, work, completion),
        ExtendedEffect::Combo(effect) => combo::resolve(state, effect, context, work, completion),
        ExtendedEffect::Ramp(effect) => ramp::resolve(state, effect, context, work, completion),
        ExtendedEffect::LivingEnd(effect) => {
            living_end::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Entry(effect) => entry::resolve(state, effect, context, work, completion),
        ExtendedEffect::Reanimator(effect) => {
            reanimator::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Domain(effect) => domain::resolve(state, effect, context),
        ExtendedEffect::Toolbox(effect) => {
            toolbox::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Esper(effect) => esper::resolve(state, effect, context, work, completion),
        ExtendedEffect::Ponza(effect) => ponza::resolve(state, effect, context, work, completion),
        ExtendedEffect::Allosaurus(effect) => {
            allosaurus::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Belcher(effect) => {
            belcher::resolve(state, effect, context, work, completion)
        }
        ExtendedEffect::Valakut(effect) => valakut::resolve(effect, work),
        ExtendedEffect::Burn(effect) => burn::resolve(state, effect, context, work, completion),
        ExtendedEffect::Eldrazi(effect) => eldrazi::resolve(state, effect, context),
        ExtendedEffect::SearchLibraryForFreeCast { filter } => {
            let search = SearchState {
                player: PlayerSpec::Controller,
                filter: filter.clone(),
                destination: ZoneType::Exile,
                remaining: u32::MAX,
                reveal: false,
                tapped: false,
                shuffle: true,
                found: vec![],
                may_cast_free: true,
                enters_with: None,
            };
            search_step(state, search, context, work, completion)
        }
        ExtendedEffect::May { .. }
        | ExtendedEffect::CreateTokenCopies { .. }
        | ExtendedEffect::ExileAndReturnTransformed { .. }
        | ExtendedEffect::Reflexive { .. }
        | ExtendedEffect::ExileCardsFromGraveyards { .. }
        | ExtendedEffect::DestroyEach { .. }
        | ExtendedEffect::EachOpponentChoosesAndSacrificesRest
        | ExtendedEffect::DiscardThenDraw { .. } => {
            deck::resolve(state, effect, context, work, completion)
        }
    }
}

pub(super) fn eval(
    state: &GameState,
    value: &ExtendedValue,
    context: &ResolutionContext,
) -> Result<u32, ActionError> {
    Ok(match value {
        ExtendedValue::Times { factor, value } => {
            factor.saturating_mul(eval_value(state, value, context)?)
        }
        ExtendedValue::ColorsOfManaSpent => state
            .cast_record(context.source_id)
            .map_or(0, |record| count(record.colors_spent.len())),
        ExtendedValue::CountersOnSource(counter) => {
            state.last_known_counter_count(context.source_id, counter)
        }
        ExtendedValue::CardsInHandBelow(limit) => {
            limit.saturating_sub(count(state.hand_size(&context.controller)))
        }
        ExtendedValue::PowerOfTappedCostCreature => state
            .turn_trackers
            .last_cost_tapped_power
            .get(&context.source_id)
            .copied()
            .unwrap_or(0),
        ExtendedValue::CardTypesInGraveyard => state.card_types_in_graveyard(&context.controller),
        ExtendedValue::OpponentsWhoLostLifeThisTurn => {
            state.opponents_who_lost_life_this_turn(&context.controller)
        }
        ExtendedValue::IfCastFor { kind, amount } => {
            state.amount_if_cast_for(context.source_id, *kind, *amount)
        }
        ExtendedValue::ManaValueOfExiledCostCards => {
            state.cast_record(context.source_id).map_or(0, |record| {
                record
                    .exiled_cost_cards
                    .iter()
                    .map(|card_id| state.mana_value(*card_id))
                    .sum()
            })
        }
        ExtendedValue::InstantsAndSorceriesExiledWithSource => {
            state.cast_record(context.source_id).map_or(0, |record| {
                count(
                    record
                        .exiled_cost_cards
                        .iter()
                        .filter(|object_id| {
                            state.objects.get(object_id).is_some_and(|card| {
                                card.definition.card_types.contains(&CardType::Instant)
                                    || card.definition.card_types.contains(&CardType::Sorcery)
                            })
                        })
                        .count(),
                )
            })
        }
        ExtendedValue::LibrarySizeHalfRoundedUp => {
            let library = state
                .player_zones
                .get(&context.controller)
                .map_or(0, |zones| zones.library.len());
            count(library.div_ceil(2))
        }
        ExtendedValue::InstantsAndSorceriesCastThisTurn => state
            .turn_trackers
            .instants_and_sorceries_cast_by(&context.controller),
        ExtendedValue::ByCastZone {
            from_hand,
            otherwise,
        } => {
            let cast_from_hand = state
                .cast_record(context.source_id)
                .is_some_and(|record| record.from_hand);
            if cast_from_hand {
                *from_hand
            } else {
                *otherwise
            }
        }
        ExtendedValue::CardsInHand => count(state.hand_size(&context.controller)),
        ExtendedValue::NoncombatDamageToOpponentsThisTurn => {
            state.noncombat_damage_to_opponents_this_turn(&context.controller)
        }
        ExtendedValue::Domain => state.domain_count(&context.controller),
    })
}

/// CR 611.2c: a continuous effect from a resolving spell or ability
/// affects the permanents it names as it resolves.
pub(super) fn add_continuous(
    state: &mut GameState,
    context: &ResolutionContext,
    objects: Vec<ObjectId>,
    layer: Layer,
    modification: Modification,
    duration: Duration,
) {
    let affected: Vec<ObjectId> = objects
        .into_iter()
        .filter(|object_id| state.battlefield.contains(object_id))
        .collect();
    if affected.is_empty() {
        return;
    }
    state.add_continuous_effect(ContinuousEffect::new(
        context.source_id,
        layer,
        duration,
        AffectedSelector::Objects(affected),
        modification,
    ));
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// Resumes the rest of the resolution after the player answers.
fn continuation(
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    answer: AnswerContinuation,
) -> Continuation {
    Continuation::new(context.clone(), work.to_vec(), completion.clone(), answer)
}

/// The error for an effect a family resolver does not handle.
fn unhandled(effect: &ExtendedEffect) -> ActionError {
    ActionError::Unimplemented(effect.name().into())
}
