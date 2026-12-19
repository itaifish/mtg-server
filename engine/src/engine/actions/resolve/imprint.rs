use crate::game::ability::IMPRINT_COUNTER_PREFIX;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::effect::{Effect, LibraryFilter};
use crate::game::state::{GameState, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::ActionError;
use super::decision::{choose_one, object_names, yes_no};
use super::unimplemented;

const IMPRINT_PROMPT: &str = "Exile a card from your hand with this permanent?";
const IMPRINT_CHOICE_PROMPT: &str = "Choose a card to exile with this permanent";

/// Exiling a card with a land, and returning it later.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        Effect::Imprint { filter } => {
            // Asking about a choice with no card to choose is a dead click.
            if imprint_candidates(state, filter, &context.controller).is_empty() {
                return Ok(());
            }
            let choose = Effect::ImprintChoose {
                filter: filter.clone(),
                source_id: context.source_id,
            };
            state.pending_decision = Some(yes_no(
                context.controller.clone(),
                IMPRINT_PROMPT,
                vec![choose],
                vec![],
            ));
        }
        Effect::ImprintChoose { filter, source_id } => {
            choose_imprinted(state, filter, *source_id, context);
        }
        Effect::ImprintChosen { card_id, source_id } => {
            state.move_object(*card_id, ZoneType::Exile);
            if let Some(source) = state.objects.get_mut(source_id) {
                source.add_counters(
                    CounterType::Named(format!("{IMPRINT_COUNTER_PREFIX}{card_id}")),
                    1,
                );
            }
        }
        Effect::ReturnImprinted => return_imprinted(state, context.source_id),
        _ => return Err(unimplemented(effect)),
    }
    Ok(())
}

fn choose_imprinted(
    state: &mut GameState,
    filter: &LibraryFilter,
    source_id: ObjectId,
    context: &ResolutionContext,
) {
    let player_id = context.controller.clone();
    let legal = imprint_candidates(state, filter, &player_id);
    if legal.is_empty() {
        return;
    }
    let options = object_names(state, &legal);
    let effects = legal
        .into_iter()
        .map(|card_id| Effect::ImprintChosen { card_id, source_id })
        .collect();
    state.pending_decision = Some(choose_one(
        player_id,
        IMPRINT_CHOICE_PROMPT,
        options,
        effects,
    ));
}

/// The cards in the player's hand the land can exile.
fn imprint_candidates(state: &GameState, filter: &LibraryFilter, player_id: &str) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .hand
                .iter()
                .copied()
                .filter(|id| {
                    state
                        .objects
                        .get(id)
                        .is_some_and(|card| filter.matches(&card.definition))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn return_imprinted(state: &mut GameState, source_id: ObjectId) {
    let mut imprinted = None;
    if let Some(source) = state.objects.get_mut(&source_id) {
        let counter = source
            .counters
            .iter()
            .find_map(|entry| match &entry.counter_type {
                CounterType::Named(name) => name
                    .strip_prefix(IMPRINT_COUNTER_PREFIX)
                    .and_then(|id| id.parse::<ObjectId>().ok())
                    .map(|id| (entry.counter_type.clone(), id)),
                _ => None,
            });
        if let Some((counter, card_id)) = counter {
            source.remove_counters(&counter, 1);
            imprinted = Some(card_id);
        }
    }
    if let Some(card_id) = imprinted {
        if state.exile.contains(&card_id) {
            state.move_object(card_id, ZoneType::Hand);
        }
    }
}
