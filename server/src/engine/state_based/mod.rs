use std::collections::{BTreeMap, BTreeSet};

use crate::game::card::{CardType, ObjectId, PlayerId, Supertype};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::state::{GameState, GameStatus};
use crate::game::zone::ZoneType;

/// CR 704.5c
const LETHAL_POISON_COUNTERS: u32 = 10;
const ASCEND_PERMANENTS: usize = 10;

/// CR 704.3: state-based actions are checked whenever a player would receive
/// priority, and checked again until none apply.
pub fn check(state: &mut GameState) {
    while check_once(state) {}

    // CR 704.5h, 704.5b: these conditions last only until this check.
    for card in state.objects.values_mut() {
        card.damaged_by_deathtouch = false;
    }
    for player in &mut state.players {
        player.drew_from_empty_library = false;
    }
}

/// Returns true if any state-based action was performed.
fn check_once(state: &mut GameState) -> bool {
    let mut changed = false;

    // CR 704.5a, 704.5b, 704.5c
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

    for loser in losers {
        state.eliminate_player(&loser);
        changed = true;
    }

    // CR 704.5d: a token outside the battlefield ceases to exist.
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
    for id in dead_tokens {
        state.remove_token(id);
        changed = true;
    }

    // CR 704.5j: the legend rule. The pending-choice system is landing in a
    // parallel branch, so the default keeps the legendary permanent that has
    // been on the battlefield longest, with the object id breaking ties.
    let mut legendaries: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
    for id in &state.battlefield {
        let Some(card) = state.objects.get(id) else {
            continue;
        };
        let is_legendary = state
            .effective_card(*id)
            .is_some_and(|effective| effective.supertypes.contains(&Supertype::Legendary));
        if is_legendary {
            legendaries
                .entry((card.controller().clone(), card.definition.name.clone()))
                .or_default()
                .push(*id);
        }
    }
    for (_, mut ids) in legendaries {
        if ids.len() < 2 {
            continue;
        }
        ids.sort_by_key(|id| {
            (
                state
                    .objects
                    .get(id)
                    .map(|card| card.zone_timestamp)
                    .unwrap_or(0),
                *id,
            )
        });
        for id in ids.into_iter().skip(1) {
            state.send_to_graveyard(id);
            changed = true;
        }
    }

    // CR 704.5i: a planeswalker with 0 loyalty is put into its graveyard.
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
    for id in zero_loyalty {
        state.send_to_graveyard(id);
        changed = true;
    }

    // CR 704.5q: +1/+1 and -1/-1 counters remove each other.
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

    // CR 704.5f, 704.5g, 704.5h
    let mut put_into_graveyard = BTreeSet::new();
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
        if zero_toughness || lethal_damage || deathtouch {
            put_into_graveyard.insert(id);
        }
    }
    for id in put_into_graveyard {
        state.send_to_graveyard(id);
        changed = true;
    }

    // CR 702.131b: ascend on a permanent gives the city's blessing at ten
    // or more permanents, and it lasts for the rest of the game.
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
    for player_id in blessed {
        if let Some(player) = state.get_player_mut(&player_id) {
            player.city_blessing = true;
            changed = true;
        }
    }

    // CR 104.2a
    if state.alive_count() <= 1 && state.status != GameStatus::Finished {
        state.status = GameStatus::Finished;
        changed = true;
    }

    changed
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_new_rules;
