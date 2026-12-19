use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TokenSource};
use crate::game::card::PlayerId;

/// CR 603.6a: internal steps of an effect whose permanents enter the
/// battlefield at the same time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntryEffect {
    /// The permanents that `effects` put onto the battlefield enter at the
    /// same time.
    Together { effects: Vec<Effect> },
    /// The permanents of the open group are all on the battlefield, so the
    /// events of their entry are emitted.
    Finish,
    /// The tokens left to create after one of them waited on a choice as
    /// it entered. `owners` names the owner of each token.
    CreateTokens {
        token: TokenSource,
        owners: Vec<PlayerId>,
    },
}

impl EntryEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Together { .. } => "EnterTogether",
            Self::Finish => "FinishEntry",
            Self::CreateTokens { .. } => "CreateTokensLeft",
        }
    }
}

impl From<EntryEffect> for Effect {
    fn from(effect: EntryEffect) -> Self {
        ExtendedEffect::Entry(effect).into()
    }
}
