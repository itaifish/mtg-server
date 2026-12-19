//! The purposeful bot as a seat player. The bot takes one step on a copy of
//! the game, and `cloning::path_for` finds the candidates that make the
//! environment apply the same actions. One bot plays every purposeful seat
//! of a game, as it does in the soak.

use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::{Bot, Style};
use mtg_env::Env;
use thiserror::Error;

use crate::cloning::{path_for, Path, Unmappable};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BotError {
    /// The bot's rules failed on the game, as a soak failure would.
    #[error("the purposeful bot failed: {0}")]
    Failed(String),
    #[error("the bot's action has no path in the decision tree: {0}")]
    Unmappable(#[from] Unmappable),
}

/// How many actions the bot may try at one decision before the decision
/// counts as unmappable. The bot sometimes starts a cast that the engine
/// takes back once its choices are made, and the environment never lists
/// such a cast. The bot remembers the cast and picks another action when
/// asked again.
pub const MAX_ATTEMPTS: usize = 8;

pub struct PurposefulBot {
    bot: Bot,
    max_steps: usize,
}

impl PurposefulBot {
    /// The bot draws its choices from a stream mixed from the game seed.
    pub fn new(game_seed: u64, max_steps: usize) -> Self {
        Self {
            bot: Bot::new(game_seed, Style::Purposeful),
            max_steps,
        }
    }

    /// The path of `seat`'s next whole action. `seat` must be at the start
    /// of an action.
    pub fn plan(&mut self, env: &Env, seat: Seat) -> Result<Path, BotError> {
        let mut last = Unmappable::NoAction;
        for _ in 0..MAX_ATTEMPTS {
            let mut scratch = env.state().clone();
            let before = self.bot.log().len();
            self.bot
                .step(&mut scratch)
                .map_err(|failure| BotError::Failed(failure.to_string()))?;
            match path_for(env, seat, &self.bot.log()[before..], self.max_steps) {
                Ok(path) => return Ok(path),
                Err(Unmappable::NoPath(steps)) => last = Unmappable::NoPath(steps),
                Err(other) => return Err(other.into()),
            }
        }
        Err(last.into())
    }
}
