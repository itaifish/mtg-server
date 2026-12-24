use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::state::GameState;
use mtg_engine::soak::{Bot, Style};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FallbackError {
    #[error("the purposeful bot failed: {0}")]
    Failed(String),
    #[error("the purposeful bot found no action")]
    NoAction,
    #[error("the purposeful bot moved the other seat before the bot")]
    OtherSeatFirst,
}

/// The purposeful bot of the soak tests, which plays one decision when the
/// trained policy cannot. One bot plays the whole game, so its limits on
/// repeated casts and activations hold from one decision to the next.
pub struct Fallback {
    bot: Bot,
}

impl Fallback {
    pub fn new(seed: u64) -> Self {
        Self {
            bot: Bot::new(seed, Style::Purposeful),
        }
    }

    /// The engine actions the purposeful bot takes for `bot_id` in `state`,
    /// in order. The bot plays them on a copy of the game.
    pub fn actions(
        &mut self,
        state: &GameState,
        bot_id: &str,
    ) -> Result<Vec<GameAction>, FallbackError> {
        let mut trial = state.clone();
        let logged = self.bot.log().len();
        self.bot
            .step(&mut trial)
            .map_err(|failure| FallbackError::Failed(failure.to_string()))?
            .ok_or(FallbackError::NoAction)?;
        let taken: Vec<GameAction> = self.bot.log()[logged..]
            .iter()
            .take_while(|action| action.player_id == bot_id)
            .map(|action| action.action.action.clone())
            .collect();
        if taken.is_empty() {
            return Err(FallbackError::OtherSeatFirst);
        }
        Ok(taken)
    }
}

/// The action that always ends the bot's decision: a pass when the engine
/// lists one, else a concession, which the engine accepts from any player
/// still in the game (CR 104.3a).
pub fn last_resort(state: &GameState, bot_id: &str) -> GameAction {
    let can_pass = state.pending_decision.is_none()
        && for_player(state, bot_id).contains(&LegalAction::PassPriority);
    if can_pass {
        GameAction::PassPriority
    } else {
        GameAction::Concede
    }
}
