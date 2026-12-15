use rand::seq::SliceRandom;

use crate::engine::actions::cast::answer_cast_choice;
use crate::engine::actions::legality::illegal;
use crate::engine::actions::resolve::deck::{
    continue_type_cull, finish_discard_then_draw, TypeCull,
};
use crate::engine::actions::ActionError;
use crate::game::ability::chosen_name_counter;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use crate::game::effect::Effect;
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
        (ExtendedAnswer::MoveChosen { destination }, DecisionAnswer::Objects(targets)) => {
            let act = |state: &mut GameState, objects| move_all(state, objects, destination);
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::PutOnBottom, DecisionAnswer::Objects(targets)) => {
            let act =
                |state: &mut GameState, objects: Vec<ObjectId>| put_on_bottom(state, &objects);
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
        (ExtendedAnswer::ChooseBasicLands { types }, DecisionAnswer::Objects(targets)) => {
            destroy_basic_lands(state, &types, &targets, continuation, decision)
        }
        (ExtendedAnswer::NameChoice { purpose, names }, DecisionAnswer::Modes(indices)) => {
            name_choice(state, purpose, &names, &indices, continuation, decision)
        }
        (ExtendedAnswer::StoneBrainExile { player }, DecisionAnswer::Objects(targets)) => {
            let act = |state: &mut GameState, objects: Vec<ObjectId>| {
                exile_named_and_draw(state, &objects, &player);
            };
            on_chosen(state, &targets, continuation, decision, act)
        }
        (ExtendedAnswer::Cast { request, choice }, answer) => {
            state.pending_decision = None;
            let result = answer_cast_choice(state, &decision.player_id, *request, choice, answer);
            finish_cast_answer(state, result, decision)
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

/// CR 205.3i: each answer stands for a different basic land type that the
/// land has, and together they cover every type. A land chosen for several
/// types is destroyed once.
fn destroy_basic_lands(
    state: &mut GameState,
    types: &[String],
    targets: &[SpellTarget],
    continuation: Continuation,
    decision: PendingDecision,
) -> Result<(), ActionError> {
    let objects = object_targets(targets)?;
    if !assign_basic_types(state, &objects, types, &mut vec![]) {
        return Err(illegal(WRONG_CONTINUATION));
    }
    state.pending_decision = None;
    let mut destroyed: Vec<ObjectId> = vec![];
    for object_id in objects {
        if !destroyed.contains(&object_id) {
            destroyed.push(object_id);
            state.send_to_graveyard(object_id);
        }
    }
    resume_continuation(state, continuation, decision)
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
    for _ in 0..drawn {
        state.draw_card(player);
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
        state.move_object(*object_id, ZoneType::Exile);
    }
    if let Some(zones) = state.player_zones.get_mut(player) {
        zones.library.shuffle(&mut state.rng);
    }
    from_hand
}

/// CR 205.3i: assign each answer a different basic land type that its land
/// has.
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
