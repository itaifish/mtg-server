use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, PlayerSpec, TokenDefinition};
use crate::game::card::ObjectId;

/// Effects of the prowess decks: card selection that exiles a card to
/// play, a token that an Equipment attaches to, and plot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TempoEffect {
    /// "Look at the top N cards of your library. Put one of them into your
    /// hand, put one of them on the bottom of your library, and exile one
    /// of them. You may play the exiled card this turn."
    LookHandBottomExile { count: u32 },
    /// Internal: the controller exiles one of `cards` that are still in
    /// their library.
    ExileOneOfLooked { cards: Vec<ObjectId> },
    /// Internal: the cards still in the library go to its bottom, and the
    /// controller may play the exiled ones this turn.
    FinishLooked { cards: Vec<ObjectId> },
    /// "Create [token]. You may attach this Equipment to it."
    CreateTokenMayAttachSource { token: Box<TokenDefinition> },
    /// Internal: CR 701.3a: attaches the source to this permanent.
    AttachSourceTo { object_id: ObjectId },
    /// "[Player] creates a tapped [token]." `player` names no target.
    CreateTappedToken {
        token: Box<TokenDefinition>,
        player: PlayerSpec,
    },
    /// CR 702.170a: the source, exiled from its owner's hand as the cost
    /// was paid, becomes plotted.
    PlotSource,
}

impl TempoEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::LookHandBottomExile { .. } => "LookHandBottomExile",
            Self::ExileOneOfLooked { .. } => "ExileOneOfLooked",
            Self::FinishLooked { .. } => "FinishLooked",
            Self::CreateTokenMayAttachSource { .. } => "CreateTokenMayAttachSource",
            Self::AttachSourceTo { .. } => "AttachSourceTo",
            Self::CreateTappedToken { .. } => "CreateTappedToken",
            Self::PlotSource => "PlotSource",
        }
    }
}

impl From<TempoEffect> for Effect {
    fn from(effect: TempoEffect) -> Self {
        ExtendedEffect::Tempo(effect).into()
    }
}
