use super::mana::{mana_sources, survivable_sources};
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::for_player;
use crate::game::card::ObjectId;
use crate::game::state::GameState;

/// Fiery Islet's colored mana costs 1 life.
const LETHAL_LIFE: i32 = 1;
const SAFE_LIFE: i32 = 2;

fn islet_and_island_at(life: i32) -> (GameState, ObjectId, ObjectId) {
    let mut state = main_phase_game();
    let islet = on_battlefield(&mut state, ALICE, registered("Fiery Islet"));
    let island = on_battlefield(&mut state, ALICE, registered("Island"));
    state.get_player_mut(ALICE).unwrap().life_total = life;
    (state, islet, island)
}

fn survivable(state: &GameState) -> Vec<ObjectId> {
    let sources = mana_sources(&for_player(state, ALICE));
    survivable_sources(state, ALICE, sources)
        .iter()
        .map(|source| source.object_id)
        .collect()
}

// CR 704.5a: a player at 0 life loses. The soak tapped Fiery Islet's "Pay 1
// life" at 1 life to cast a spell, lost the game, and logged the cast as
// refused ("you don't have priority", "no such ability on this object").
#[test]
fn the_bot_does_not_tap_a_land_whose_life_payment_would_lose_the_game() {
    let (state, islet, island) = islet_and_island_at(LETHAL_LIFE);

    let sources = survivable(&state);

    assert!(!sources.contains(&islet));
    assert!(sources.contains(&island));
}

#[test]
fn the_bot_taps_a_land_that_costs_life_it_can_spare() {
    let (state, islet, island) = islet_and_island_at(SAFE_LIFE);

    let sources = survivable(&state);

    assert!(sources.contains(&islet));
    assert!(sources.contains(&island));
}
