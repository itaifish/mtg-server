use crate::engine::actions::etb::enter_battlefield_under;
use crate::engine::actions::legality::is_legal_target_from;
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::effect::belcher::{BelcherEffect, BelcherStep};
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ExtendedValue, ObjectRef};
use crate::game::effect::{target_requirements, Effect, TargetSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};

use super::super::deck::create_token;
use super::super::refs::{eval_value, referenced_objects};
use super::super::tokens::token_definition_of_object;
use super::{continuation, set_copy_targets};

const MOUNTAIN: &str = "Mountain";
const MOUNTAIN_MULTIPLIER: u32 = 2;
/// CR 702.175a: "a copy of it, except it's 1/1".
const OFFSPRING_SIZE: i32 = 1;
const SINGLE_TARGET: usize = 1;
const STUN_PROMPT: &str = "Choose creatures to put a stun counter on";
const BOTTOM_ORDER_PROMPT: &str =
    "Order the revealed cards for the bottom of your library. The first card ends up at the bottom";
const ORDER_CHOICE_MINIMUM: usize = 2;
const NONE: u32 = 0;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &BelcherEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        BelcherEffect::RevealUntilLandDealDamage { target } => {
            reveal_until_land(state, context, target, work);
        }
        BelcherEffect::RetargetToSource { spell } => {
            for entry_id in referenced_objects(state, spell, context)? {
                retarget_to_source(state, entry_id, context.source_id);
            }
        }
        BelcherEffect::CounterIfManaValueIsX { spell } => {
            let exiled = eval_value(
                state,
                &Value::Extended(ExtendedValue::ManaValueOfExiledCostCards),
                context,
            )?;
            let x = context.x.saturating_add(exiled);
            let matches = referenced_objects(state, spell, context)?
                .into_iter()
                .any(|entry_id| state.mana_value(entry_id) == x);
            if matches {
                work.push(
                    ExtendedEffect::CounterSpell {
                        spell: ObjectRef::Spec(spell.clone()),
                    }
                    .into(),
                );
            }
        }
        BelcherEffect::TapAllCreaturesThenStun { player } => {
            let tapped = tap_all_creatures(state, &targeted_players(player, context));
            let has_energy = state
                .get_player(&context.controller)
                .is_some_and(|player| player.energy > NONE);
            if has_energy && !tapped.is_empty() {
                work.push(
                    ExtendedEffect::PayAnyAmountOfEnergy {
                        then: BelcherEffect::StunUpToX { tapped }.into(),
                    }
                    .into(),
                );
            }
        }
        BelcherEffect::StunUpToX { tapped } => {
            let candidates: Vec<ObjectId> = tapped
                .iter()
                .copied()
                .filter(|object_id| state.battlefield.contains(object_id))
                .collect();
            let most = context.x.min(count(candidates.len()));
            if most > NONE {
                ask_stun(state, context, work, completion, most, candidates);
            }
        }
        // CR 608.2h: a creature that left the battlefield is copied as it
        // last existed there.
        BelcherEffect::OffspringCopy => {
            if state.objects.contains_key(&context.source_id) {
                let mut definition = token_definition_of_object(state, context.source_id)?;
                definition.power = Some(OFFSPRING_SIZE);
                definition.toughness = Some(OFFSPRING_SIZE);
                if let Some(token) = definition.token_source.as_mut() {
                    token.power = Some(OFFSPRING_SIZE);
                    token.toughness = Some(OFFSPRING_SIZE);
                }
                create_token(state, &context.controller, definition);
                state.log_token_copy_entered(context.source_id);
            }
        }
        BelcherEffect::BottomInChosenOrder { cards } => {
            if cards.len() < ORDER_CHOICE_MINIMUM {
                put_on_bottom(state, &context.controller, cards);
            } else {
                ask_bottom_order(state, context, work, completion, cards.clone());
            }
        }
        BelcherEffect::ReturnIfManaValueAtMostX { target } => {
            let cards = referenced_objects(state, target, context)?;
            for card in cards {
                let in_graveyard = state
                    .player_zones
                    .get(&context.controller)
                    .is_some_and(|zones| zones.graveyard.contains(&card));
                if in_graveyard && state.mana_value(card) <= context.x {
                    let resume =
                        Continuation::effects(context.clone(), work.to_vec(), completion.clone());
                    work.clear();
                    enter_battlefield_under(state, card, &context.controller, Some(resume))?;
                }
            }
        }
        BelcherEffect::Answered { step, chosen } => match step {
            BelcherStep::Stun => {
                for object_id in chosen_objects(chosen) {
                    if let Some(card) = state.objects.get_mut(&object_id) {
                        card.add_counters(CounterType::Stun, 1);
                    }
                }
            }
            BelcherStep::BottomOrder => {
                put_on_bottom(state, &context.controller, &chosen_objects(chosen));
            }
        },
    }
    Ok(())
}

/// CR 701.20a: the revealed cards stay in the library until the land is
/// found. A library with no land card is revealed in full.
fn reveal_until_land(
    state: &mut GameState,
    context: &ResolutionContext,
    target: &TargetSpec,
    work: &mut Vec<Effect>,
) {
    let library: Vec<ObjectId> = state
        .player_zones
        .get(&context.controller)
        .map(|zones| zones.library.iter().rev().copied().collect())
        .unwrap_or_default();
    let mut revealed = vec![];
    let mut land = None;
    for card in library {
        revealed.push(card);
        if card_has_type(state, card, CardType::Land) {
            land = Some(card);
            break;
        }
    }
    state.log_revealed(&context.controller, &revealed);
    let nonland = count(revealed.len()) - u32::from(land.is_some());
    let is_mountain = land.is_some_and(|land| {
        state
            .objects
            .get(&land)
            .is_some_and(|card| card.definition.subtypes.iter().any(|t| t == MOUNTAIN))
    });
    let damage = if is_mountain {
        nonland.saturating_mul(MOUNTAIN_MULTIPLIER)
    } else {
        nonland
    };
    work.push(BelcherEffect::BottomInChosenOrder { cards: revealed }.into());
    work.push(Effect::DealDamage {
        amount: Value::Constant(damage),
        target: target.clone(),
    });
}

/// CR 115.7: the new target must be legal for the spell, and the spell must
/// have exactly one target. Otherwise the target does not change.
fn retarget_to_source(state: &mut GameState, entry_id: ObjectId, source_id: ObjectId) {
    let Some(entry) = state.stack.entry(entry_id) else {
        return;
    };
    if entry.targets.len() != SINGLE_TARGET {
        return;
    }
    let effect = state
        .cast_record(entry_id)
        .and_then(|record| record.effect.clone())
        .or_else(|| {
            state
                .objects
                .get(&entry_id)
                .and_then(|card| card.definition.spell_effect.clone())
        });
    let Some(effect) = effect else {
        return;
    };
    let new_target = SpellTarget::Object(source_id);
    let legal = target_requirements(&effect).first().is_some_and(|kinds| {
        is_legal_target_from(
            state,
            &entry.controller,
            Some(entry.source_id()),
            kinds,
            &new_target,
        )
    });
    if legal && state.battlefield.contains(&source_id) {
        set_copy_targets(state, entry_id, vec![new_target]);
    }
}

/// CR 701.26a: each untapped creature the players control becomes tapped.
/// Returns the creatures tapped this way.
fn tap_all_creatures(state: &mut GameState, players: &[String]) -> Vec<ObjectId> {
    let creatures: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                players.iter().any(|player| player == card.controller())
                    && state
                        .effective_card(*object_id)
                        .is_some_and(|effective| effective.is_creature())
            })
        })
        .collect();
    creatures
        .into_iter()
        .filter(|object_id| state.tap_permanent(*object_id))
        .collect()
}

fn targeted_players(target: &TargetSpec, context: &ResolutionContext) -> Vec<String> {
    match target {
        TargetSpec::Chosen { index, .. } => match context.targets.get(*index) {
            Some(Some(SpellTarget::Player(player_id))) => vec![player_id.clone()],
            _ => vec![],
        },
        TargetSpec::Each(_) | TargetSpec::Source => vec![],
    }
}

fn ask_stun(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    most: u32,
    candidates: Vec<ObjectId>,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::Belcher(BelcherStep::Stun));
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: NONE,
            max: most,
            legal: candidates.into_iter().map(SpellTarget::Object).collect(),
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: STUN_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

fn ask_bottom_order(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    cards: Vec<ObjectId>,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::Belcher(BelcherStep::BottomOrder));
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::OrderObjects { objects: cards },
        prompt: BOTTOM_ORDER_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

/// Puts `cards` on the bottom of the library of `player_id`, the first of
/// them lowest.
fn put_on_bottom(state: &mut GameState, player_id: &str, cards: &[ObjectId]) {
    let Some(zones) = state.player_zones.get_mut(player_id) else {
        return;
    };
    for card in cards.iter().rev() {
        if let Some(position) = zones.library.iter().position(|id| id == card) {
            zones.library.remove(position);
            zones.library.insert(0, *card);
        }
    }
}

fn chosen_objects(chosen: &[SpellTarget]) -> Vec<ObjectId> {
    chosen
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}

fn card_has_type(state: &GameState, object_id: ObjectId, card_type: CardType) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.card_types.contains(&card_type))
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}
