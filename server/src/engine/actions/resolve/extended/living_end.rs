use rand::seq::SliceRandom;

use crate::engine::actions::etb::enter_battlefield_under;
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::counter::CounterType;
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::extended::ObjectEpoch;
use crate::game::effect::living_end::{time_counter, LivingEndEffect};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::event::PendingTrigger;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_players;
use super::{blink, continuation};

pub(crate) const CAST_SUSPENDED_TRIGGER: &str =
    "When the last time counter is removed from this card, you may cast it without paying its mana cost.";
pub(crate) const STUN_TRIGGER: &str =
    "Tap up to that many target creatures and put a stun counter on each of them.";
const LOOKED_PROMPT: &str = "Choose the card to put into your hand";
const STEAL_PROMPT: &str = "Choose a creature card to put onto the battlefield";
const ONE: u32 = 1;
/// Stun counters put on each tapped creature.
const STUN_COUNTERS: u32 = 1;

/// Effects of the cascade and graveyard decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &LivingEndEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    match effect {
        LivingEndEffect::Cascade { mana_value } => {
            cascade(state, context, work, completion, *mana_value);
        }
        LivingEndEffect::BottomExiled { cards } => {
            let still_exiled: Vec<ObjectId> = cards
                .iter()
                .copied()
                .filter(|card| state.exile.contains(card))
                .collect();
            put_on_bottom_in_random_order(state, &still_exiled);
        }
        LivingEndEffect::Suspend { time_counters } => {
            // CR 122.1: counters go on the card in exile, which
            // `put_counters` leaves alone since it is for permanents.
            if state.exile.contains(&context.source_id) {
                if let Some(card) = state.objects.get_mut(&context.source_id) {
                    card.add_counters(time_counter(), *time_counters);
                }
            }
        }
        LivingEndEffect::RemoveTimeCounter => remove_time_counter(state, context),
        LivingEndEffect::CastSuspended => {
            offer_free_cast(state, context, work, completion, context.source_id);
        }
        LivingEndEffect::LivingEnd => living_end(state, context, work),
        LivingEndEffect::ReturnTogether { card } => {
            let card = BlinkEffect::ReturnExiled {
                card: *card,
                reward: None,
            };
            if let Err(error) = blink::resolve(state, &card, context, work, completion) {
                state.finish_simultaneous_entry();
                return Err(error);
            }
        }
        LivingEndEffect::FinishReturn => state.finish_simultaneous_entry(),
        LivingEndEffect::GraveyardToBottom { player } => {
            for player_id in referenced_players(state, player, context) {
                let graveyard = graveyard_of(state, &player_id);
                put_on_bottom_in_random_order(state, &graveyard);
            }
        }
        LivingEndEffect::LookOneToHandRestToGraveyard { count } => {
            ask_looked_card(state, context, work, completion, *count);
        }
        LivingEndEffect::SplitLooked { hand, graveyard } => {
            state.move_object(*hand, ZoneType::Hand);
            for card in graveyard {
                state.move_object(*card, ZoneType::Graveyard);
            }
        }
        LivingEndEffect::StealCreatureFromLibrary { player } => {
            for player_id in referenced_players(state, player, context) {
                ask_stolen_creature(state, context, work, completion, &player_id);
            }
        }
        LivingEndEffect::PutStolenCreature { object_id } => {
            let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            work.clear();
            enter_battlefield_under(state, *object_id, controller, Some(resume))?;
        }
        LivingEndEffect::IfColorSpentAtLeast {
            color,
            amount,
            effect,
        } => {
            let spent = state
                .cast_record(context.source_id)
                .map_or(0, |record| record.mana_of_color_spent(*color));
            if spent >= *amount {
                work.push((**effect).clone());
            }
        }
        LivingEndEffect::DiscardThenStun { count } => {
            work.push(
                LivingEndEffect::StunForDiscarded {
                    before: graveyard_of(state, controller),
                }
                .into(),
            );
            work.push(Effect::Discard {
                count: Value::Constant(*count),
                player: PlayerSpec::Controller,
            });
        }
        LivingEndEffect::ShuffleLibrary { player_id } => shuffle_library(state, player_id),
        LivingEndEffect::StunForDiscarded { before } => {
            stun_for_discarded(state, context, before);
        }
    }
    Ok(())
}

fn graveyard_of(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| zones.graveyard.clone())
        .unwrap_or_default()
}

fn library_top(state: &GameState, player_id: &str) -> Option<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .and_then(|zones| zones.library.last().copied())
}

fn is_card_type(state: &GameState, object_id: ObjectId, card_type: CardType) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.front_face().card_types.contains(&card_type))
}

/// The cards go to the bottom of their owners' libraries in a random order.
/// The library's bottom is its first element.
fn put_on_bottom_in_random_order(state: &mut GameState, cards: &[ObjectId]) {
    let mut cards = cards.to_vec();
    cards.shuffle(&mut state.rng);
    for card in cards {
        state.move_object(card, ZoneType::Library);
        let Some(owner) = state.objects.get(&card).map(|object| object.owner.clone()) else {
            continue;
        };
        if let Some(zones) = state.player_zones.get_mut(&owner) {
            if let Some(position) = zones.library.iter().position(|id| *id == card) {
                zones.library.remove(position);
                zones.library.insert(0, card);
            }
        }
    }
}

/// CR 702.85a: the found card's mana value is less than `mana_value`.
/// The rule also needs the mana value of the resulting spell to be less.
/// For every card in the cascade decks the two numbers are the same, since
/// a free cast has X of 0. A split card, an adventurer or a modal
/// double-faced card can become a spell with another mana value, so a deck
/// with one of those would need the check made on the spell on the stack.
fn cascade(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
    mana_value: u32,
) {
    let mut exiled = vec![];
    let mut hit = None;
    while let Some(top) = library_top(state, &context.controller) {
        state.move_object(top, ZoneType::Exile);
        if !state.exile.contains(&top) {
            break;
        }
        exiled.push(top);
        if !is_card_type(state, top, CardType::Land) && state.mana_value(top) < mana_value {
            hit = Some(top);
            break;
        }
    }
    work.push(LivingEndEffect::BottomExiled { cards: exiled }.into());
    if let Some(card) = hit {
        offer_free_cast(state, context, work, completion, card);
    }
}

/// CR 702.85a, 702.62a: the controller may cast the exiled card without
/// paying its mana cost. CR 307.5: a player who can cast spells only when
/// they could cast a sorcery can't cast one while an ability resolves.
fn offer_free_cast(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    card_id: ObjectId,
) {
    if !state.exile.contains(&card_id) || state.casts_only_as_sorcery(&context.controller) {
        return;
    }
    let name = state
        .objects
        .get(&card_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_default();
    let answer = AnswerContinuation::YesNo {
        yes: vec![BlinkEffect::CastExiledFree {
            card_id,
            targets: vec![],
        }
        .into()],
        no: vec![],
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: format!("Cast {name} without paying its mana cost?"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 702.62a: the last counter removed makes a second trigger that casts
/// the card.
fn remove_time_counter(state: &mut GameState, context: &ResolutionContext) {
    let source = context.source_id;
    if !state.exile.contains(&source) {
        return;
    }
    let Some(card) = state.objects.get_mut(&source) else {
        return;
    };
    if card.remove_counters(&time_counter(), ONE) == 0 {
        return;
    }
    if card.counter_count(&time_counter()) > 0 {
        return;
    }
    state.pending_triggers.push(PendingTrigger {
        source_id: source,
        controller: context.controller.clone(),
        effect: LivingEndEffect::CastSuspended.into(),
        needs_targets: false,
        target_optional: false,
        description: CAST_SUSPENDED_TRIGGER.into(),
    });
}

/// CR 101.4: each player acts in turn order, and the cards of every player
/// move before the next step starts.
/// CR 603.6a: the returned cards enter at the same time.
fn living_end(state: &mut GameState, context: &ResolutionContext, work: &mut Vec<Effect>) {
    let players = referenced_players(state, &PlayerSpec::Each, context);
    let mut exiled: Vec<ObjectEpoch> = vec![];
    for player_id in &players {
        for card in graveyard_of(state, player_id) {
            if !is_card_type(state, card, CardType::Creature) {
                continue;
            }
            state.move_object(card, ZoneType::Exile);
            if state.exile.contains(&card) {
                exiled.extend(state.object_epoch(card));
            }
        }
    }
    let creatures: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state
                .effective_card(*object_id)
                .is_some_and(|card| card.card_types.contains(&CardType::Creature))
        })
        .collect();
    for creature in creatures {
        state.sacrifice_by_controller(creature);
    }
    state.begin_simultaneous_entry();
    work.push(LivingEndEffect::FinishReturn.into());
    for card in exiled.into_iter().rev() {
        work.push(LivingEndEffect::ReturnTogether { card }.into());
    }
}

fn card_names(state: &GameState, cards: &[ObjectId]) -> Vec<String> {
    cards
        .iter()
        .map(|card| {
            state
                .objects
                .get(card)
                .map(|object| object.definition.name.clone())
                .unwrap_or_default()
        })
        .collect()
}

fn ask_looked_card(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    count: u32,
) {
    let library = state
        .player_zones
        .get(&context.controller)
        .map(|zones| zones.library.clone())
        .unwrap_or_default();
    let looked: Vec<ObjectId> = library
        .iter()
        .rev()
        .take(usize::try_from(count).unwrap_or(usize::MAX))
        .copied()
        .collect();
    if looked.is_empty() {
        return;
    }
    let options = looked
        .iter()
        .map(|hand| {
            LivingEndEffect::SplitLooked {
                hand: *hand,
                graveyard: looked.iter().copied().filter(|card| card != hand).collect(),
            }
            .into()
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE,
            max: ONE,
            options: card_names(state, &looked),
        },
        prompt: LOOKED_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

/// CR 701.19b: a search for a card with a stated quality may find nothing,
/// so the choice includes no card. The library is shuffled either way.
fn ask_stolen_creature(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    player_id: &PlayerId,
) {
    let creatures: Vec<ObjectId> = state
        .player_zones
        .get(player_id)
        .map(|zones| zones.library.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|card| is_card_type(state, *card, CardType::Creature))
        .collect();
    let mut after = work.to_vec();
    after.push(shuffle_library_of(player_id));
    if creatures.is_empty() {
        shuffle_library(state, player_id);
        return;
    }
    let options = creatures
        .iter()
        .map(|object_id| {
            LivingEndEffect::PutStolenCreature {
                object_id: *object_id,
            }
            .into()
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE,
            max: ONE,
            options: card_names(state, &creatures),
        },
        prompt: STEAL_PROMPT.into(),
        continuation: continuation(
            context,
            &after,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

fn shuffle_library_of(player_id: &PlayerId) -> Effect {
    LivingEndEffect::ShuffleLibrary {
        player_id: player_id.clone(),
    }
    .into()
}

fn shuffle_library(state: &mut GameState, player_id: &str) {
    let GameState {
        player_zones, rng, ..
    } = state;
    if let Some(zones) = player_zones.get_mut(player_id) {
        zones.library.shuffle(rng);
    }
}

/// CR 603.12: the reflexive trigger targets up to as many creatures as
/// nonland cards were discarded.
fn stun_for_discarded(state: &mut GameState, context: &ResolutionContext, before: &[ObjectId]) {
    let discarded = graveyard_of(state, &context.controller)
        .into_iter()
        .filter(|card| !before.contains(card))
        .filter(|card| !is_card_type(state, *card, CardType::Land))
        .count();
    if discarded == 0 {
        return;
    }
    let taps = (0..discarded)
        .flat_map(|index| {
            let target = TargetSpec::Chosen {
                index,
                valid_kinds: vec![TargetKind::Creature],
            };
            [
                Effect::Tap {
                    target: target.clone(),
                },
                Effect::AddCounters {
                    target,
                    counter: CounterType::Stun,
                    count: Value::Constant(STUN_COUNTERS),
                },
            ]
        })
        .collect();
    state.pending_triggers.push(PendingTrigger {
        source_id: context.source_id,
        controller: context.controller.clone(),
        effect: RampEffect::UpToTargets {
            fewest: 0,
            effect: Box::new(Effect::Sequence(taps)),
        }
        .into(),
        needs_targets: true,
        target_optional: true,
        description: STUN_TRIGGER.into(),
    });
}
