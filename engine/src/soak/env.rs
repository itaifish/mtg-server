//! The environment variables that the ignored soak tests read.

use std::env;
use std::str::FromStr;

use super::matchup::Deck;
use super::style::Styles;

/// The seeds each matchup plays.
pub(crate) const SEEDS: &str = "MTG_SOAK_SEEDS";
/// The first seed of a soak, and the seed of a traced game.
pub(crate) const FIRST_SEED: &str = "MTG_SOAK_FIRST_SEED";
/// A name in `Styles::named`. Every seed plays that style. Without it the
/// soak plays `Styles::Mixed`.
pub(crate) const STYLE: &str = "MTG_SOAK_STYLE";
/// The turn a traced game stops after.
pub(crate) const TURN_CAP: &str = "MTG_SOAK_TURN_CAP";
/// The deck of each seat in a traced game, by the name in `Deck::named`.
pub(crate) const FIRST_DECK: &str = "MTG_SOAK_FIRST_DECK";
pub(crate) const SECOND_DECK: &str = "MTG_SOAK_SECOND_DECK";

/// The legal sets soak checks one step in this many.
pub(crate) const LEGAL_SETS_PERIOD: &str = "MTG_SOAK_LEGAL_SETS_PERIOD";

pub(crate) fn number_or<T: FromStr>(name: &str, default: T) -> T {
    env::var(name)
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

pub(crate) fn styles() -> Styles {
    env::var(STYLE)
        .ok()
        .and_then(|value| Styles::named(value.trim()))
        .unwrap_or_default()
}

pub(crate) fn deck_or(name: &str, default: Deck) -> Deck {
    match env::var(name) {
        Ok(value) => {
            Deck::named(value.trim()).unwrap_or_else(|| panic!("{name}={value} names no deck"))
        }
        Err(_) => default,
    }
}
