use std::collections::BTreeSet;

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::state::{GameState, GameStatus};
use crate::game::zone::ZoneType;

mod cleanup;
mod legend;

pub(crate) use cleanup::{answer_cleanup_discard, check_new_step};
pub(crate) use legend::answer_legend_rule;

/// CR 704.5c
const LETHAL_POISON_COUNTERS: u32 = 10;
const ASCEND_PERMANENTS: usize = 10;

/// CR 704.3: state-based actions are checked whenever a player would receive
/// priority, and checked again until none apply. Returns whether any was
/// performed.
pub fn check(state: &mut GameState) -> bool {
    let mut performed = false;
    while check_once(state) {
        performed = true;
    }

    // CR 704.5h, 704.5b: these conditions last only until this check.
    for card in state.objects.values_mut() {
        card.damaged_by_deathtouch = false;
    }
    for player in &mut state.players {
        player.drew_from_empty_library = false;
    }
    performed
}

/// A state-based action. Returns whether it was performed.
type StateBasedAction = fn(&mut GameState) -> bool;

/// CR 704.5: the state-based actions in the order this engine checks them.
const STATE_BASED_ACTIONS: [StateBasedAction; 10] = [
    players_lose,
    tokens_cease_to_exist,
    legend_rule,
    planeswalkers_without_loyalty_die,
    counters_cancel,
    creatures_die,
    unattach_equipment,
    sagas_are_sacrificed,
    city_blessing,
    game_ends,
];

/// Returns true if any state-based action was performed.
fn check_once(state: &mut GameState) -> bool {
    let mut changed = false;
    for action in STATE_BASED_ACTIONS {
        changed |= action(state);
    }
    changed
}

/// CR 704.5a, 704.5b, 704.5c
fn players_lose(state: &mut GameState) -> bool {
    let losers: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| {
            !p.has_lost
                && (p.life_total <= 0
                    || p.poison_counters >= LETHAL_POISON_COUNTERS
                    || p.drew_from_empty_library)
        })
        .map(|p| p.id.clone())
        .collect();
    for loser in &losers {
        state.eliminate_player(loser);
    }
    !losers.is_empty()
}

/// CR 704.5d: a token outside the battlefield ceases to exist.
fn tokens_cease_to_exist(state: &mut GameState) -> bool {
    let dead_tokens: Vec<ObjectId> = state
        .objects
        .iter()
        .filter(|(id, card)| {
            card.is_token()
                && state
                    .find_zone(**id)
                    .is_some_and(|(zone, _)| zone != ZoneType::Battlefield)
        })
        .map(|(&id, _)| id)
        .collect();
    for id in &dead_tokens {
        state.remove_token(*id);
    }
    !dead_tokens.is_empty()
}

/// CR 704.5j: the controller waits on no other decision when it chooses.
fn legend_rule(state: &mut GameState) -> bool {
    state.pending_decision.is_none() && legend::apply(state)
}

/// CR 704.5i: a planeswalker with 0 loyalty is put into its graveyard.
fn planeswalkers_without_loyalty_die(state: &mut GameState) -> bool {
    let zero_loyalty: Vec<ObjectId> = state
        .battlefield_of_type(CardType::Planeswalker)
        .into_iter()
        .filter(|id| {
            state
                .objects
                .get(id)
                .is_some_and(|object| object.total_loyalty() == 0)
        })
        .collect();
    for id in &zero_loyalty {
        state.send_to_graveyard(*id);
    }
    !zero_loyalty.is_empty()
}

/// CR 704.5q: +1/+1 and -1/-1 counters remove each other.
fn counters_cancel(state: &mut GameState) -> bool {
    let mut changed = false;
    for id in &state.battlefield {
        let Some(card) = state.objects.get_mut(id) else {
            continue;
        };
        let plus = CounterType::plus_one_plus_one();
        let minus = CounterType::minus_one_minus_one();
        let removed = card.counter_count(&plus).min(card.counter_count(&minus));
        if removed > 0 {
            card.remove_counters(&plus, removed);
            card.remove_counters(&minus, removed);
            changed = true;
        }
    }
    changed
}

/// CR 704.5f, 704.5g, 704.5h
fn creatures_die(state: &mut GameState) -> bool {
    let mut put_into_graveyard = BTreeSet::new();
    let mut destroyed = BTreeSet::new();
    for id in state.battlefield_of_type(CardType::Creature) {
        let Some(effective) = state.effective_card(id) else {
            continue;
        };
        let Some(card) = state.objects.get(&id) else {
            continue;
        };
        let toughness = effective.toughness.unwrap_or(0);
        let indestructible = effective.has_keyword(&Keyword::Indestructible);
        // CR 704.5f is not destruction, so indestructible does not apply.
        let zero_toughness = toughness <= 0;
        // CR 702.12b: indestructible ignores lethal damage and deathtouch
        // destruction.
        let lethal_damage = toughness > 0
            && card.damage_marked > 0
            && card.damage_marked >= toughness as u32
            && !indestructible;
        let deathtouch = toughness > 0 && card.damaged_by_deathtouch && !indestructible;
        if zero_toughness {
            put_into_graveyard.insert(id);
        } else if lethal_damage || deathtouch {
            destroyed.insert(id);
        }
    }
    let changed = !put_into_graveyard.is_empty() || !destroyed.is_empty();
    for id in put_into_graveyard {
        state.send_to_graveyard(id);
    }
    // CR 704.5g, 704.5h: lethal damage and deathtouch destroy the creature,
    // so regeneration can replace it (CR 701.19a).
    for id in destroyed {
        state.destroy(id);
    }
    changed
}

/// CR 704.5n
fn unattach_equipment(state: &mut GameState) -> bool {
    state.unattach_illegal_equipment()
}

/// CR 714.4
fn sagas_are_sacrificed(state: &mut GameState) -> bool {
    state.sacrifice_finished_sagas()
}

/// CR 702.131b: ascend on a permanent gives the city's blessing at ten
/// or more permanents, and it lasts for the rest of the game.
fn city_blessing(state: &mut GameState) -> bool {
    let blessed: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|player| !player.city_blessing)
        .filter(|player| {
            let mut permanents = state
                .battlefield
                .iter()
                .filter_map(|id| state.objects.get(id))
                .filter(|card| card.controller() == &player.id);
            let count = permanents.clone().count();
            count >= ASCEND_PERMANENTS && permanents.any(|card| card.has_keyword(&Keyword::Ascend))
        })
        .map(|player| player.id.clone())
        .collect();
    let mut changed = false;
    for player_id in blessed {
        if let Some(player) = state.get_player_mut(&player_id) {
            player.city_blessing = true;
            changed = true;
        }
    }
    changed
}

/// CR 104.2a
fn game_ends(state: &mut GameState) -> bool {
    if state.alive_count() <= 1 && state.status != GameStatus::Finished {
        state.status = GameStatus::Finished;
        return true;
    }
    false
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cleanup;
#[cfg(test)]
mod tests_cleanup_discard;
#[cfg(test)]
mod tests_legend;
#[cfg(test)]
mod tests_new_rules;
