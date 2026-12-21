use std::collections::BTreeSet;

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::continuous::while_frozen;
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::state::{GameState, GameStatus, LETHAL_POISON_COUNTERS};
use crate::game::zone::ZoneType;

mod cleanup;
mod exile_return;
mod legend;

pub(crate) use cleanup::{answer_cleanup_discard, check_new_step};
pub(crate) use legend::answer_legend_rule;

const ASCEND_PERMANENTS: usize = 10;

/// CR 704.3: state-based actions are checked whenever a player would receive
/// priority, and checked again until none apply. Returns whether any was
/// performed.
pub fn check(state: &mut GameState) -> bool {
    let mut performed = false;
    // CR 616.1: an object that waits on a replacement choice is not moved
    // again, so the check stops until the choice is made.
    // CR 104.1: a game that has ended checks nothing more.
    while !state.has_waiting_zone_change()
        && state.status != GameStatus::Finished
        && check_once(state)
    {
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

/// CR 704.5: the state-based actions that need no choice, in the order this
/// engine applies them after collecting the objects they move.
const STATE_BASED_ACTIONS: [StateBasedAction; 8] = [
    counters_cancel,
    unattach_equipment,
    unattach_auras,
    sagas_are_sacrificed,
    city_blessing,
    game_ends,
    tokens_cease_to_exist,
    card_copies_cease_to_exist,
];

/// Returns true if any state-based action was performed.
fn check_once(state: &mut GameState) -> bool {
    // CR 704.3: the state-based actions are performed at the same time, so
    // every object they move is found before any of them moves.
    let removals = Removals::collect(state);
    let mut changed = removals.apply(state);
    for action in STATE_BASED_ACTIONS {
        changed |= action(state);
    }
    // CR 704.3: a legendary permanent that dies in this check is not offered
    // to the legend rule, so the rule waits until the other actions are done.
    changed || legend_rule(state) || exile_return::return_ended_exiles(state)
}

/// The players and objects one check removes at the same time.
#[derive(Default)]
struct Removals {
    losers: Vec<PlayerId>,
    put_into_graveyard: BTreeSet<ObjectId>,
    destroyed: BTreeSet<ObjectId>,
}

impl Removals {
    fn collect(state: &GameState) -> Self {
        while_frozen(state, || Self::gather(state))
    }

    fn gather(state: &GameState) -> Self {
        let mut removals = Self {
            losers: losing_players(state),
            ..Self::default()
        };
        removals
            .put_into_graveyard
            .extend(planeswalkers_without_loyalty(state));
        dying_creatures(state, &mut removals);
        removals
    }

    fn apply(self, state: &mut GameState) -> bool {
        let changed = !self.losers.is_empty()
            || !self.put_into_graveyard.is_empty()
            || !self.destroyed.is_empty();
        if !self.losers.is_empty() {
            for loser in &self.losers {
                state.log_lost_game(loser);
            }
            state.eliminate_players(&self.losers);
        }
        // A player who left the game takes the objects they are the owner of
        // (CR 800.4a), so those are no longer here to move.
        for id in self.put_into_graveyard {
            if state.battlefield.contains(&id) {
                state.send_to_graveyard(id);
            }
        }
        // CR 704.5g, 704.5h: lethal damage and deathtouch destroy the
        // creature, so regeneration can replace it (CR 701.19a).
        for id in self.destroyed {
            if state.battlefield.contains(&id) {
                state.destroy(id);
            }
        }
        changed
    }
}

/// CR 704.5a, 704.5b, 704.5c
fn losing_players(state: &GameState) -> Vec<PlayerId> {
    state
        .players
        .iter()
        .filter(|p| {
            !p.has_lost
                && (p.life_total <= 0
                    || p.poison_counters >= LETHAL_POISON_COUNTERS
                    || p.drew_from_empty_library
                    || p.lost_to_effect)
        })
        .map(|p| p.id.clone())
        .collect()
}

/// CR 704.5e: a copy of a card in a zone other than the stack or the
/// battlefield ceases to exist. A copy that is being cast waits in exile
/// while its caster answers a decision of the cast.
fn card_copies_cease_to_exist(state: &mut GameState) -> bool {
    if state.pending_decision.is_some() {
        return false;
    }
    let copies: Vec<ObjectId> = state
        .exile
        .iter()
        .copied()
        .filter(|id| state.objects.get(id).is_some_and(|card| card.is_copy))
        .collect();
    for copy in &copies {
        state.remove_token(*copy);
    }
    !copies.is_empty()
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
fn planeswalkers_without_loyalty(state: &GameState) -> Vec<ObjectId> {
    state
        .battlefield_of_type(CardType::Planeswalker)
        .into_iter()
        .filter(|id| {
            state
                .objects
                .get(id)
                .is_some_and(|object| object.total_loyalty() == 0)
        })
        .collect()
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
fn dying_creatures(state: &GameState, removals: &mut Removals) {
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
            removals.put_into_graveyard.insert(id);
        } else if lethal_damage || deathtouch {
            removals.destroyed.insert(id);
        }
    }
}

/// CR 704.5n
fn unattach_equipment(state: &mut GameState) -> bool {
    state.unattach_illegal_equipment()
}

/// CR 704.5m
fn unattach_auras(state: &mut GameState) -> bool {
    state.unattach_illegal_auras()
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

/// CR 104.1, 104.2a
fn game_ends(state: &mut GameState) -> bool {
    state.end_game_if_decided()
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cleanup;
#[cfg(test)]
mod tests_cleanup_discard;
#[cfg(test)]
mod tests_game_end_decisions;
#[cfg(test)]
mod tests_legend;
#[cfg(test)]
mod tests_loss_log;
#[cfg(test)]
mod tests_new_rules;
#[cfg(test)]
mod tests_simultaneous;
