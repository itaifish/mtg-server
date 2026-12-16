use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, Filter, PlayerSpec, TargetSpec};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::stack::SpellTarget;

/// Effects of the control decks: an effect that another player carries out,
/// card selection from the top of a library, ending the turn, and casting
/// a copy of an imprinted card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlEffect {
    /// "[first]. Its controller [then].": `then` resolves with the
    /// controller of the target as "you". CR 608.2h: the controller and the
    /// power are read before `first` moves the target. With `power_as_x`,
    /// `then` reads that power as `Value::X`.
    ForTargetController {
        target: TargetSpec,
        first: Box<Effect>,
        then: Box<Effect>,
        power_as_x: bool,
    },
    /// Internal: `effect` resolves with `player` as its controller and `x`
    /// as its X, then the resolution goes back to the player who had it.
    AsPlayer {
        player: PlayerId,
        x: u32,
        effect: Box<Effect>,
    },
    /// "Look at the top N cards of your library. You may reveal a card
    /// that passes `filters` from among them and put it into your hand.
    /// Put the rest on the bottom of your library in a random order."
    LookAtTopMayTake { count: u32, filters: Vec<Filter> },
    /// Internal: the cards of `LookAtTopMayTake` that are still in the
    /// library go to its bottom in a random order.
    BottomInRandomOrder { cards: Vec<ObjectId> },
    /// "Each player shuffles their hand and graveyard into their library."
    ShuffleHandAndGraveyardIntoLibrary { player: PlayerSpec },
    /// CR 723.1: "If it's your turn, end the turn."
    EndTheTurnIfYours,
    /// "Until your next turn, you may cast sorcery spells as though they
    /// had flash."
    MayCastSorceriesAsFlash,
    /// "You may copy the exiled card. If you do, you may cast the copy
    /// without paying its mana cost." (CR 707.12)
    CastCopyOfImprinted,
    /// Internal: makes the copy of `card_id` and starts to cast it with
    /// the targets chosen so far.
    CastImprintedCopy {
        card_id: ObjectId,
        targets: Vec<SpellTarget>,
    },
    /// Internal: the resolution goes on with `player` as its controller
    /// and `x` as its X.
    SetController { player: PlayerId, x: u32 },
}

impl ControlEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ForTargetController { .. } => "ForTargetController",
            Self::AsPlayer { .. } => "AsPlayer",
            Self::LookAtTopMayTake { .. } => "LookAtTopMayTake",
            Self::BottomInRandomOrder { .. } => "BottomInRandomOrder",
            Self::ShuffleHandAndGraveyardIntoLibrary { .. } => "ShuffleHandAndGraveyardIntoLibrary",
            Self::EndTheTurnIfYours => "EndTheTurnIfYours",
            Self::MayCastSorceriesAsFlash => "MayCastSorceriesAsFlash",
            Self::CastCopyOfImprinted => "CastCopyOfImprinted",
            Self::CastImprintedCopy { .. } => "CastImprintedCopy",
            Self::SetController { .. } => "SetController",
        }
    }
}

impl From<ControlEffect> for Effect {
    fn from(effect: ControlEffect) -> Self {
        ExtendedEffect::Control(effect).into()
    }
}
