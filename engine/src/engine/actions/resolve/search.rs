use rand::seq::SliceRandom;

use crate::game::card::{ObjectId, PlayerId};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::allosaurus::AllosaurusEffect;
use crate::game::effect::{Effect, PlayerSpec, SearchState};
use crate::game::state::{
    AnswerContinuation, Continuation, GameState, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::etb::{enter_battlefield_under_tapped, Entry};
use super::super::legality::illegal;
use super::super::ActionError;
use super::decision::choose_one_then;
use super::refs::search_player;
use super::unimplemented;

const FIND_NOTHING: &str = "Find nothing";
const NO_SEARCH_DESTINATION: &str = "a search cannot put a card there";

/// Library searches and the steps that resume them.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::SearchLibrary {
            filter,
            destination,
            count,
            reveal,
            tapped,
            shuffle,
        } => {
            let search = SearchState {
                player: PlayerSpec::Controller,
                filter: filter.clone(),
                destination: *destination,
                remaining: *count,
                reveal: *reveal,
                tapped: *tapped,
                shuffle: *shuffle,
                found: vec![],
                may_cast_free: false,
                enters_with: None,
            };
            search_step(state, search, context, work, completion)
        }
        Effect::SearchStep(search) => search_step(state, search.clone(), context, work, completion),
        Effect::SearchPlace { search, index } => {
            place_found(state, search, *index, context, completion)
        }
        _ => Err(unimplemented(effect)),
    }
}

/// CR 701.23: the searching player looks at their library and may find a
/// card. The engine asks for one card at a time so the answer travels with
/// the effect that resumes the search.
pub(super) fn search_step(
    state: &mut GameState,
    search: SearchState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, &search.player, context);
    if search.remaining == 0 {
        return place_found(state, &search, 0, context, completion);
    }

    let (mut options, mut effects) = search_options(state, &search, &player_id);
    if options.is_empty() {
        return place_found(state, &search, 0, context, completion);
    }

    // CR 701.23b: a player may fail to find a card with the stated quality.
    options.push(FIND_NOTHING.into());
    effects.push(Effect::SearchPlace {
        search: search.clone(),
        index: 0,
    });

    let continuation = Continuation::new(
        context.clone(),
        work.to_vec(),
        completion.clone(),
        AnswerContinuation::ChooseOptions { options: effects },
    );
    let prompt = format!(
        "Search your library ({} card(s) left to find)",
        search.remaining
    );
    state.pending_decision = Some(choose_one_then(player_id, prompt, options, continuation));
    Ok(())
}

/// The cards the search may find next, from the top of the library down,
/// with the step that resumes the search after each one.
fn search_options(
    state: &GameState,
    search: &SearchState,
    player_id: &PlayerId,
) -> (Vec<String>, Vec<Effect>) {
    let library = state
        .player_zones
        .get(player_id)
        .map(|zones| zones.library.clone())
        .unwrap_or_default();
    let mut options = vec![];
    let mut effects = vec![];
    for object_id in library.into_iter().rev() {
        if search.found.contains(&object_id) {
            continue;
        }
        let Some(card) = state.objects.get(&object_id) else {
            continue;
        };
        if !state.card_matches_search(object_id, &search.filter) {
            continue;
        }
        let mut next = search.clone();
        next.found.push(object_id);
        next.remaining -= 1;
        options.push(card.definition.name.clone());
        effects.push(Effect::SearchStep(next));
    }
    (options, effects)
}

/// CR 701.24b: the cards found by the search are not shuffled into the
/// library. They are put in their destination afterwards.
/// CR 400.1: until a found card is put there, it stays on top of the
/// library. A shock land asks its controller whether to pay life before it
/// enters, and while that question waits the land is still in the library.
fn place_found(
    state: &mut GameState,
    search: &SearchState,
    index: usize,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, &search.player, context);
    if index == 0 && search.found.is_empty() {
        state.log_search_found_nothing(&player_id);
    }
    if search.shuffle {
        if let Some(zones) = state.player_zones.get_mut(&player_id) {
            zones.library.retain(|id| !search.found.contains(id));
            zones.library.shuffle(&mut state.rng);
            zones.library.extend(search.found.iter().copied());
        }
    }

    let together = search.destination == ZoneType::Battlefield;
    // CR 603.6a: the found cards enter the battlefield in one event.
    if together && index == 0 {
        state.begin_simultaneous_entry();
    }
    let Some(object_id) = search.found.get(index).copied() else {
        if together {
            state.finish_simultaneous_entry();
        }
        return Ok(());
    };
    let next = index + 1;
    let mut next_search = search.clone();
    next_search.shuffle = false;

    let placed = Placement {
        object_id,
        player_id: &player_id,
        next,
        next_search: &next_search,
    };
    match place_one(state, search, placed, context, completion) {
        Ok(Entry::Entered) => place_found(state, &next_search, next, context, completion),
        Ok(Entry::AwaitsChoice) => Ok(()),
        Err(error) => {
            state.finish_simultaneous_entry();
            Err(error)
        }
    }
}

struct Placement<'a> {
    object_id: ObjectId,
    player_id: &'a PlayerId,
    next: usize,
    next_search: &'a SearchState,
}

fn place_one(
    state: &mut GameState,
    search: &SearchState,
    placed: Placement,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<Entry, ActionError> {
    let Placement {
        object_id,
        player_id,
        next,
        next_search,
    } = placed;
    match search.destination {
        ZoneType::Library => {
            // CR 701.23: putting the found cards on top does not change
            // their zone.
            if let Some(zones) = state.player_zones.get_mut(player_id) {
                zones.library.retain(|id| *id != object_id);
                zones.library.push(object_id);
            }
        }
        ZoneType::Battlefield => {
            // CR 110.5b: a card put onto the battlefield tapped enters
            // tapped, which abilities that trigger on a permanent entering
            // tapped see.
            let counter = search.enters_with.clone().map(|counter| {
                Effect::from(AllosaurusEffect::CounterOnEntered { object_id, counter })
            });
            // The work is a stack, so the counter goes on before the search
            // places the next card.
            let resume_effects = [Effect::SearchPlace {
                search: next_search.clone(),
                index: next,
            }]
            .into_iter()
            .chain(counter)
            .collect();
            let resume = Continuation::effects(context.clone(), resume_effects, completion.clone());
            let entry = enter_battlefield_under_tapped(
                state,
                object_id,
                player_id,
                Some(resume),
                search.tapped,
            )?;
            if entry == Entry::Entered {
                if let Some(counter) = search.enters_with.clone() {
                    state.put_counters_on_entered(object_id, counter);
                }
            }
            return Ok(entry);
        }
        ZoneType::Hand | ZoneType::Graveyard | ZoneType::Exile => {
            state.move_object(object_id, search.destination);
            if search.destination == ZoneType::Exile && search.may_cast_free {
                if let Some(object) = state.object_epoch(object_id) {
                    state.add_rule_effect(
                        RuleEffectKind::MayCastFree {
                            object,
                            player: player_id.clone(),
                            mana_value_below: None,
                        },
                        Duration::UntilEndOfTurn,
                    );
                }
            }
        }
        ZoneType::Stack | ZoneType::Command | ZoneType::None => {
            return Err(illegal(NO_SEARCH_DESTINATION));
        }
    }
    Ok(Entry::Entered)
}
