//! Who plays a seat: a network checkpoint or one of the scripted bots. A
//! player's label is the contract's opponent form, `checkpoint:<id>` or
//! `bot:<name>@<version>`, and the evaluation result files use the same
//! labels.

use std::fmt;
use std::str::FromStr;

use mtg_bots_contract::episode::{CheckpointId, Opponent};
use mtg_bots_contract::ContractError;
use thiserror::Error;

/// The version in a bot's label. A change to how a bot plays bumps it, so
/// results of the old and the new bot never mix.
pub const BOT_VERSION: &str = "1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotKind {
    /// The soak's purposeful bot, which carries the Ruby Storm plan line.
    Purposeful,
    /// A uniform choice among the listed candidates, from the policy stream.
    Random,
}

const BOT_NAMES: [(BotKind, &str); 2] = [
    (BotKind::Purposeful, "purposeful"),
    (BotKind::Random, "random"),
];

impl BotKind {
    pub fn name(self) -> &'static str {
        BOT_NAMES
            .iter()
            .find(|(kind, _)| *kind == self)
            .map(|(_, name)| *name)
            .expect("BOT_NAMES lists every bot")
    }

    pub fn named(name: &str) -> Option<Self> {
        BOT_NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(kind, _)| *kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Player {
    Checkpoint(CheckpointId),
    Bot(BotKind),
}

#[derive(Debug, Error)]
pub enum PlayerError {
    #[error(transparent)]
    Label(#[from] ContractError),
    #[error("{label} names no known bot; the bots are purposeful and random")]
    UnknownBot { label: String },
    #[error("{label} names bot version {found}, and this binary plays version {BOT_VERSION}")]
    BotVersion { label: String, found: String },
}

impl Player {
    pub fn opponent(&self) -> Opponent {
        match self {
            Self::Checkpoint(checkpoint) => Opponent::Checkpoint(checkpoint.clone()),
            Self::Bot(kind) => Opponent::bot(kind.name(), BOT_VERSION)
                .expect("bot names and BOT_VERSION are valid labels"),
        }
    }

    pub fn checkpoint(&self) -> Option<&CheckpointId> {
        match self {
            Self::Checkpoint(checkpoint) => Some(checkpoint),
            Self::Bot(_) => None,
        }
    }
}

impl fmt::Display for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.opponent().fmt(f)
    }
}

impl FromStr for Player {
    type Err = PlayerError;

    fn from_str(label: &str) -> Result<Self, Self::Err> {
        match label.parse::<Opponent>()? {
            Opponent::Checkpoint(checkpoint) => Ok(Self::Checkpoint(checkpoint)),
            Opponent::Bot { name, version } => {
                let kind = BotKind::named(&name).ok_or_else(|| PlayerError::UnknownBot {
                    label: label.to_owned(),
                })?;
                if version != BOT_VERSION {
                    return Err(PlayerError::BotVersion {
                        label: label.to_owned(),
                        found: version,
                    });
                }
                Ok(Self::Bot(kind))
            }
        }
    }
}
