use crate::engine::actions::etb::{enter_battlefield_under, enter_battlefield_under_tapped, Entry};
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification, RuleEffectKind,
};
use crate::game::effect::allosaurus::{face_down_definition, AllosaurusEffect, AllosaurusStep};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::{Effect, LibraryFilter, PlayerSpec, SearchState, TargetSpec};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::search::search_step;
use super::continuation;

const CREATURES_FROM_HAND_PROMPT: &str =
    "Choose any number of creature cards to put onto the battlefield";
const SACRIFICE_FOR_POWER_PROMPT: &str = "You may sacrifice another creature";
const GENESIS_LAND_PROMPT: &str = "You may put a land card onto the battlefield tapped";
const GENESIS_CARD_PROMPT: &str = "Choose a card to put into your hand";
const MANIFEST_PROMPT: &str = "Choose a card to manifest";
const ONE: u32 = 1;
const NONE: u32 = 0;
const MANIFEST_DREAD_LOOK: usize = 2;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &AllosaurusEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        AllosaurusEffect::SearchBySacrificedManaValue {
            plus,
            exact,
            counter,
        } => {
            let sacrificed = state
                .cast_record(context.source_id)
                .and_then(|record| record.sacrificed_mana_value)
                .unwrap_or_default();
            let mana_value = sacrificed.saturating_add(*plus);
            let filter = LibraryFilter {
                card_types: vec![CardType::Creature],
                mana_value_at_most: Some(mana_value),
                mana_value_at_least: exact.then_some(mana_value),
                ..Default::default()
            };
            let search = SearchState {
                player: PlayerSpec::Controller,
                filter,
                destination: ZoneType::Battlefield,
                remaining: ONE,
                reveal: false,
                tapped: false,
                shuffle: true,
                found: vec![],
                may_cast_free: false,
                enters_with: counter.clone(),
            };
            search_step(state, search, context, work, completion)?;
        }
        AllosaurusEffect::ExileSourceSpell => {
            if state.stack.contains(&context.source_id) {
                state.move_object(context.source_id, ZoneType::Exile);
            }
        }
        AllosaurusEffect::PutCreaturesFromHand => {
            let candidates = hand_creatures(state, &context.controller);
            let most = count(candidates.len());
            if most > NONE {
                ask(
                    state,
                    context,
                    (work, completion),
                    (NONE, most, candidates),
                    CREATURES_FROM_HAND_PROMPT,
                    AllosaurusStep::CreaturesFromHand,
                );
            }
        }
        AllosaurusEffect::MaySacrificeAnotherForPower => {
            let candidates = other_creatures(state, context);
            if !candidates.is_empty() {
                ask(
                    state,
                    context,
                    (work, completion),
                    (NONE, ONE, candidates),
                    SACRIFICE_FOR_POWER_PROMPT,
                    AllosaurusStep::SacrificeForPower,
                );
            }
        }
        AllosaurusEffect::HasteAndPumpByPower { target } => {
            for object_id in target_objects(target, context) {
                haste_and_pump(state, context.source_id, object_id);
            }
        }
        AllosaurusEffect::LandOrCardFromTop { look } => {
            let looked = top_of_library(state, &context.controller, *look as usize);
            ask_genesis_land(state, context, work, completion, looked);
        }
        AllosaurusEffect::DamageDividedByLands { targets } => {
            let amount = lands_controlled(state, &context.controller);
            let declared: Vec<Option<SpellTarget>> = targets
                .iter()
                .filter_map(|target| match target {
                    TargetSpec::Chosen { index, .. } => context.targets.get(*index).cloned(),
                    TargetSpec::Each(_) | TargetSpec::Source => None,
                })
                .collect();
            state.deal_declared_divided_damage(context.source_id, amount, &declared);
        }
        AllosaurusEffect::VeilOfSummer { colors } => {
            veil_of_summer(state, &context.controller, colors);
        }
        AllosaurusEffect::ManifestDread => {
            let looked = top_of_library(state, &context.controller, MANIFEST_DREAD_LOOK);
            match looked.as_slice() {
                [] => {}
                [only] => {
                    manifest(state, *only, context, work, completion)?;
                }
                _ => ask(
                    state,
                    context,
                    (work, completion),
                    (ONE, ONE, looked.clone()),
                    MANIFEST_PROMPT,
                    AllosaurusStep::Manifest { looked },
                ),
            }
        }
        AllosaurusEffect::TurnFaceUp => {
            if let Some(card) = state.objects.get_mut(&context.source_id) {
                card.end_copy();
            }
        }
        AllosaurusEffect::CounterOnEntered { object_id, counter } => {
            state.put_counters_on_entered(*object_id, counter.clone());
        }
        AllosaurusEffect::Answered { step, chosen } => {
            let chosen: Vec<ObjectId> = chosen
                .iter()
                .filter_map(|target| match target {
                    SpellTarget::Object(object_id) => Some(*object_id),
                    SpellTarget::Player(_) => None,
                })
                .collect();
            answered(state, step, chosen, context, work, completion)?;
        }
    }
    Ok(())
}

fn answered(
    state: &mut GameState,
    step: &AllosaurusStep,
    chosen: Vec<ObjectId>,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match step {
        AllosaurusStep::CreaturesFromHand => {
            put_from_hand(state, chosen, context, work, completion)?;
        }
        AllosaurusStep::SacrificeForPower => {
            let Some(creature) = chosen.first().copied() else {
                return Ok(());
            };
            let power = state
                .effective_card(creature)
                .and_then(|card| card.power)
                .map_or(0, |power| u32::try_from(power).unwrap_or(0));
            state.sacrifice(&context.controller, creature);
            if !state.battlefield.contains(&creature) {
                state.gain_life(&context.controller, power);
                state.draw_cards(&context.controller, power);
            }
        }
        AllosaurusStep::GenesisLand { looked } => {
            let Some(land) = chosen.first().copied().filter(|land| looked.contains(land)) else {
                ask_genesis_card(state, context, work, completion, looked.clone());
                return Ok(());
            };
            let rest = looked
                .iter()
                .copied()
                .filter(|card| *card != land)
                .collect();
            work.push(ControlEffect::BottomInRandomOrder { cards: rest }.into());
            let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            let controller = context.controller.clone();
            enter_battlefield_under_tapped(state, land, &controller, Some(resume), true)?;
        }
        AllosaurusStep::GenesisCard { looked } => {
            let card = chosen.first().copied().filter(|card| looked.contains(card));
            if let Some(card) = card {
                state.move_object(card, ZoneType::Hand);
            }
            let rest = looked
                .iter()
                .copied()
                .filter(|looked| Some(*looked) != card)
                .collect();
            work.push(ControlEffect::BottomInRandomOrder { cards: rest }.into());
        }
        AllosaurusStep::Manifest { looked } => {
            let Some(card) = chosen.first().copied().filter(|card| looked.contains(card)) else {
                return Ok(());
            };
            for other in looked.iter().filter(|other| **other != card) {
                if is_in_library(state, &context.controller, *other) {
                    state.move_object(*other, ZoneType::Graveyard);
                }
            }
            manifest(state, card, context, work, completion)?;
        }
    }
    Ok(())
}

type Choice = (u32, u32, Vec<ObjectId>);

fn ask(
    state: &mut GameState,
    context: &ResolutionContext,
    (work, completion): (&[Effect], &ResolutionCompletion),
    (min, max, legal): Choice,
    prompt: &str,
    step: AllosaurusStep,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::Allosaurus(step));
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min,
            max,
            legal: legal.into_iter().map(SpellTarget::Object).collect(),
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: prompt.into(),
        continuation: continuation(context, work, completion, answer),
    });
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn target_objects(target: &TargetSpec, context: &ResolutionContext) -> Vec<ObjectId> {
    match target {
        TargetSpec::Chosen { index, .. } => match context.targets.get(*index) {
            Some(Some(SpellTarget::Object(object_id))) => vec![*object_id],
            _ => vec![],
        },
        TargetSpec::Source => vec![context.source_id],
        TargetSpec::Each(_) => vec![],
    }
}

fn hand_creatures(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .filter(|card_id| {
                    state.objects.get(card_id).is_some_and(|card| {
                        card.definition.card_types.contains(&CardType::Creature)
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn other_creatures(state: &GameState, context: &ResolutionContext) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| *object_id != context.source_id)
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == &context.controller)
                && state
                    .effective_card(*object_id)
                    .is_some_and(|card| card.is_creature())
        })
        .collect()
}

fn lands_controlled(state: &GameState, player_id: &str) -> u32 {
    let lands = state
        .battlefield
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
                && state
                    .effective_card(**object_id)
                    .is_some_and(|card| card.card_types.contains(&CardType::Land))
        })
        .count();
    count(lands)
}

/// The top `look` cards of the library, top card first.
fn top_of_library(state: &GameState, player_id: &str, look: usize) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| zones.library.iter().rev().take(look).copied().collect())
        .unwrap_or_default()
}

fn is_in_library(state: &GameState, player_id: &str, card_id: ObjectId) -> bool {
    state
        .player_zones
        .get(player_id)
        .is_some_and(|zones| zones.library.contains(&card_id))
}

/// CR 603.6a: the creature cards enter at the same time. A card that waits
/// on an entry choice resumes the rest after it.
fn put_from_hand(
    state: &mut GameState,
    chosen: Vec<ObjectId>,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    state.begin_simultaneous_entry();
    let controller = context.controller.clone();
    let mut remaining = chosen.into_iter();
    while let Some(card) = remaining.next() {
        if !state.is_in_hand(&controller, card) {
            continue;
        }
        let rest: Vec<SpellTarget> = remaining.clone().map(SpellTarget::Object).collect();
        let mut resume_work = work.to_vec();
        resume_work.push(
            AllosaurusEffect::Answered {
                step: AllosaurusStep::CreaturesFromHand,
                chosen: rest,
            }
            .into(),
        );
        let resume = Continuation::effects(context.clone(), resume_work, completion.clone());
        if enter_battlefield_under(state, card, &controller, Some(resume))? == Entry::AwaitsChoice {
            return Ok(());
        }
    }
    state.finish_simultaneous_entry();
    Ok(())
}

/// CR 608.2h: the creature gets haste and +X/+X until end of turn, where X
/// is its power as the ability resolves.
fn haste_and_pump(state: &mut GameState, source_id: ObjectId, object_id: ObjectId) {
    let Some(power) = state.effective_card(object_id).and_then(|card| card.power) else {
        return;
    };
    let affected = AffectedSelector::Object(object_id);
    state.add_continuous_effect(ContinuousEffect::new(
        source_id,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        affected.clone(),
        Modification::AddKeyword(Keyword::Haste),
    ));
    state.add_continuous_effect(ContinuousEffect::new(
        source_id,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        affected,
        Modification::ModifyPT {
            power,
            toughness: power,
        },
    ));
}

fn ask_genesis_land(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    looked: Vec<ObjectId>,
) {
    let lands: Vec<ObjectId> = looked
        .iter()
        .copied()
        .filter(|card_id| {
            state
                .objects
                .get(card_id)
                .is_some_and(|card| card.definition.card_types.contains(&CardType::Land))
        })
        .collect();
    if lands.is_empty() {
        ask_genesis_card(state, context, work, completion, looked);
        return;
    }
    ask(
        state,
        context,
        (work, completion),
        (NONE, ONE, lands),
        GENESIS_LAND_PROMPT,
        AllosaurusStep::GenesisLand { looked },
    );
}

fn ask_genesis_card(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    looked: Vec<ObjectId>,
) {
    if looked.is_empty() {
        return;
    }
    ask(
        state,
        context,
        (work, completion),
        (ONE, ONE, looked.clone()),
        GENESIS_CARD_PROMPT,
        AllosaurusStep::GenesisCard { looked },
    );
}

/// CR 101.2, 702.11d
fn veil_of_summer(state: &mut GameState, player_id: &str, colors: &[Color]) {
    let opponent_cast = state
        .living_turn_order
        .iter()
        .filter(|player| player.as_str() != player_id)
        .any(|opponent| state.turn_trackers.cast_spell_of_color(opponent, colors));
    if opponent_cast {
        state.draw_cards(player_id, ONE);
    }
    state.add_rule_effect(
        RuleEffectKind::SpellsCantBeCountered(player_id.to_string()),
        Duration::UntilEndOfTurn,
    );
    // CR 611.2c
    let permanents = state
        .battlefield
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == player_id)
        })
        .filter_map(|object_id| state.object_epoch(*object_id))
        .collect();
    state.add_rule_effect(
        RuleEffectKind::HexproofFromColors {
            player: player_id.to_string(),
            colors: colors.to_vec(),
            permanents,
        },
        Duration::UntilEndOfTurn,
    );
}

/// CR 701.40a: the card is turned face down, then put onto the battlefield.
/// CR 400.7: it becomes a new object with a fresh id, so its library id
/// tells no one which card it is.
/// CR 701.40f: a card that does not get there is face up again.
fn manifest(
    state: &mut GameState,
    card_id: ObjectId,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(card_id) = state.renew_hidden_object_id(card_id) else {
        return Ok(());
    };
    let Some(card) = state.objects.get_mut(&card_id) else {
        return Ok(());
    };
    let face_down = face_down_definition(&card.definition);
    card.become_copy(face_down);
    let controller = context.controller.clone();
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    let entry = enter_battlefield_under(state, card_id, &controller, Some(resume))?;
    if entry == Entry::Entered && !state.battlefield.contains(&card_id) {
        if let Some(card) = state.objects.get_mut(&card_id) {
            card.end_copy();
        }
    }
    Ok(())
}
