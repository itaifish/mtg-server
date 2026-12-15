use std::num::ParseIntError;

/// The environment variable that pins the seed of every new game.
pub const GAME_SEED_ENV_VAR: &str = "MTG_GAME_SEED";

/// Where the RNG seed of a new game comes from.
///
/// With a pinned seed, two games created with the same decklists shuffle the
/// same way. That makes a local run repeatable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSeed {
    pinned: Option<u64>,
}

impl GameSeed {
    /// `value` is the content of `MTG_GAME_SEED`, if the variable is set.
    pub fn parse(value: Option<&str>) -> Result<Self, ParseIntError> {
        let pinned = value.map(|seed| seed.trim().parse()).transpose()?;
        Ok(Self { pinned })
    }

    pub fn next_seed(&self) -> u64 {
        self.pinned.unwrap_or_else(rand::random)
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned.is_some()
    }
}

#[cfg(test)]
mod tests;
