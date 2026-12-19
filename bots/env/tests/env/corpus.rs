//! The fuzz corpus the tests share: random games of the first experiment's
//! four seat-cells, and of Boros Energy against Eldrazi Tron for the smoke
//! test.

use std::env;

use mtg_env::fuzz::experiment_cells;
use mtg_env::{Deck, Matchup};

/// Raises the number of games each test plays.
const GAMES_VARIABLE: &str = "MTG_ENV_GAMES";

/// The games per matchup, from `MTG_ENV_GAMES` or `default`.
pub fn games(default: u64) -> u64 {
    env::var(GAMES_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

/// The experiment's seat-cells: Ruby Storm and Esper Goryo's in every seat.
pub fn experiment() -> Vec<Matchup> {
    experiment_cells()
}

/// Boros Energy against Eldrazi Tron, from both seats.
pub fn smoke() -> Vec<Matchup> {
    [
        (Deck::BorosEnergy, Deck::EldraziTron),
        (Deck::EldraziTron, Deck::BorosEnergy),
    ]
    .into_iter()
    .map(|(first, second)| Matchup { first, second })
    .collect()
}
