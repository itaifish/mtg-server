use std::path::Path;
use std::sync::Arc;

use mtg_engine::soak::Deck;

use super::policy::SeatPolicy;

/// The environment variable with the path of the trained policy's
/// `policy.onnx`. Without it the server offers no bot opponent.
pub const BOT_POLICY_PATH_ENV_VAR: &str = "MTG_BOT_POLICY_PATH";
/// The name of the bot's seat in every game view.
pub const BOT_PLAYER_NAME: &str = "Trained bot";
/// Experiment 1 trained the policy only on games between these two presets.
/// It reads any decklist, so the lobby allows every deck and labels these.
pub const TRAINED_DECKS: [Deck; 2] = [Deck::RubyStorm, Deck::EsperGoryos];

const NOT_BUILT_REASON: &str = "This server was built without the trained bot.";
const NOT_CONFIGURED_REASON: &str = "This server has no trained bot model.";
const LOAD_FAILED_REASON: &str =
    "The trained bot model did not load. The server log has the cause.";

/// Why the server offers no bot opponent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The server was built without the `trained-bot` feature.
    NotBuilt,
    /// `MTG_BOT_POLICY_PATH` is not set.
    NotConfigured,
    /// The model or ONNX Runtime did not load. The cause names paths on the
    /// server, so it goes to the log and no client sees it.
    LoadFailed,
}

impl Unavailable {
    /// The reason the lobby shows.
    pub fn reason(self) -> &'static str {
        match self {
            Self::NotBuilt => NOT_BUILT_REASON,
            Self::NotConfigured => NOT_CONFIGURED_REASON,
            Self::LoadFailed => LOAD_FAILED_REASON,
        }
    }
}

/// Loads the trained policy from a `policy.onnx` file. The error is for the
/// server log.
pub type LoadPolicy = fn(&Path) -> Result<Arc<dyn SeatPolicy>, String>;

/// The bot opponent this server offers.
#[derive(Clone)]
pub enum BotOpponent {
    Available(Arc<dyn SeatPolicy>),
    Unavailable(Unavailable),
}

impl BotOpponent {
    /// The opponent for `path`, the content of `MTG_BOT_POLICY_PATH`.
    /// `loader` is `None` in a server built without the `trained-bot`
    /// feature.
    pub fn configured(path: Option<&str>, loader: Option<LoadPolicy>) -> Self {
        let Some(load) = loader else {
            return Self::Unavailable(Unavailable::NotBuilt);
        };
        let Some(path) = path.map(str::trim).filter(|path| !path.is_empty()) else {
            return Self::Unavailable(Unavailable::NotConfigured);
        };
        match load(Path::new(path)) {
            Ok(policy) => {
                tracing::info!(path, "the trained bot model loaded");
                Self::Available(policy)
            }
            Err(error) => {
                tracing::error!(path, %error, "the trained bot model did not load");
                Self::Unavailable(Unavailable::LoadFailed)
            }
        }
    }

    pub fn unavailable(&self) -> Option<Unavailable> {
        match self {
            Self::Available(_) => None,
            Self::Unavailable(why) => Some(*why),
        }
    }

    /// The trained policy. A server without one still plays the bot's seat
    /// in games that started while it had one, with the purposeful bot.
    pub fn policy(&self) -> Option<Arc<dyn SeatPolicy>> {
        match self {
            Self::Available(policy) => Some(Arc::clone(policy)),
            Self::Unavailable(_) => None,
        }
    }

    /// The `id` in `presetDecks.json` of each deck the policy trained on.
    pub fn trained_deck_ids() -> Vec<String> {
        TRAINED_DECKS
            .iter()
            .map(|deck| deck.preset_id().to_string())
            .collect()
    }
}
