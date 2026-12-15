use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::state::{GameState, GameStatus};

/// CR 704.5c
const LETHAL_POISON_COUNTERS: u32 = 10;

/// CR 704.3: state-based actions are checked whenever a player would receive
/// priority, and checked again until none apply.
pub fn check(state: &mut GameState) {
    while check_once(state) {}
}

/// Returns true if any state-based action was performed.
fn check_once(state: &mut GameState) -> bool {
    let mut changed = false;

    // CR 704.5a, 704.5c
    let losers: Vec<PlayerId> = state
        .players
        .iter()
        .filter(|p| {
            !p.has_lost && (p.life_total <= 0 || p.poison_counters >= LETHAL_POISON_COUNTERS)
        })
        .map(|p| p.id.clone())
        .collect();

    for loser in losers {
        state.eliminate_player(&loser);
        changed = true;
    }

    // CR 704.5f, 704.5g
    let lethal: Vec<ObjectId> = state
        .battlefield_of_type(CardType::Creature)
        .into_iter()
        .filter(|&id| {
            state
                .objects
                .get(&id)
                .map(|card| {
                    let toughness = card.effective_toughness().unwrap_or(0);
                    toughness <= 0 || card.damage_marked >= toughness as u32
                })
                .unwrap_or(false)
        })
        .collect();

    for id in lethal {
        // TODO: replacement effects (e.g., indestructible, regenerate)
        state.send_to_graveyard(id);
        changed = true;
    }

    // TODO: CR 704.5i, a planeswalker with 0 loyalty goes to the graveyard
    // TODO: CR 704.5q, +1/+1 and -1/-1 counters annihilate

    // CR 104.2a
    if state.alive_count() <= 1 && state.status != GameStatus::Finished {
        state.status = GameStatus::Finished;
        changed = true;
    }

    changed
}

#[cfg(test)]
mod tests;
