use serde::{Deserialize, Serialize};

use super::extended::{ExtendedEffect, ObjectEpoch, ObjectRef};
use super::{Effect, LibraryFilter, PlayerSpec, TargetSpec};
use crate::game::card::ObjectId;
use crate::game::mana::{Color, ManaCost};

/// What happens after a land from the hand enters through `PutLandFromHand`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LandDropFollowUp {
    Nothing,
    /// "If you do, draw a card and repeat this process."
    DrawAndRepeat,
    /// "If you put a Cave onto the battlefield this way, you gain N life."
    GainLifeIfCave(u32),
}

/// Effects of the land ramp decks: lands put onto the battlefield from the
/// hand, lands traded for lands from the library, and searches whose size
/// is set as they resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RampEffect {
    /// "You may put a land card from your hand onto the battlefield."
    PutLandFromHand {
        tapped: bool,
        follow_up: LandDropFollowUp,
    },
    /// Internal: the land card chosen for `PutLandFromHand`.
    PutChosenLand {
        object_id: ObjectId,
        tapped: bool,
        follow_up: LandDropFollowUp,
    },
    /// "Sacrifice any number of lands. Search your library for up to that
    /// many land cards, put them onto the battlefield tapped, then
    /// shuffle." The lands are chosen and sacrificed as it resolves.
    SacrificeLandsThenSearch,
    /// Internal: searches for as many lands as the controller had more
    /// than now, which is how many `SacrificeLandsThenSearch` sacrificed.
    SearchForSacrificedLands { lands_before: u32 },
    /// "Search your library for a [filter] card with mana value X or less,
    /// put it onto the battlefield, then shuffle."
    SearchWithManaValueAtMostX { filter: LibraryFilter },
    /// "Shuffle [this card] into its owner's library."
    ShuffleSourceIntoLibrary,
    /// "Pay [cost]. If you don't, you lose the game."
    PayManaOrLose { cost: ManaCost },
    /// Internal: pays `cost`, or loses the game when the mana is not there.
    PayManaElseLose { cost: ManaCost },
    /// CR 104.3e: the controller loses the game.
    LoseTheGame,
    /// "Target creature doesn't untap during its controller's next untap
    /// step."
    DoesntUntapNextUntapStep { target: TargetSpec },
    /// CR 601.2c: `effect` names `fewest` or more of its targets, up to all
    /// of them, such as "up to two target artifacts".
    UpToTargets { fewest: usize, effect: Box<Effect> },
    /// "This deals `amount` damage to each creature with flying" when
    /// `flying` is set, and to each creature without flying otherwise.
    DamageEachCreature { amount: u32, flying: bool },
    /// "[effect] if mana of `color` was spent to cast this spell."
    IfColorSpent { color: Color, effect: Box<Effect> },
    /// Earthbend N: "Target land you control becomes a 0/0 creature with
    /// haste that's still a land. Put N +1/+1 counters on it. When it dies
    /// or is exiled, return it to the battlefield tapped."
    Earthbend { target: TargetSpec, counters: u32 },
    /// Internal: the delayed trigger of `Earthbend` returns the card.
    ReturnToBattlefieldTapped { object_id: ObjectId },
    /// "Target player exiles a card from their graveyard." The player
    /// chooses the card.
    PlayerExilesGraveyardCard { player: PlayerSpec },
    /// Internal: the card chosen for `PlayerExilesGraveyardCard`.
    ExileCard { object_id: ObjectId },
    /// "Untap it", for the permanent of the event that triggered the
    /// ability.
    UntapObject { object: ObjectRef },
    /// Internal: `UntapObject` with the permanent bound as the ability
    /// triggers. CR 400.7: a permanent that left and came back is a new
    /// object and stays tapped.
    UntapPermanent { object: ObjectEpoch },
    /// "Copy target instant or sorcery spell you control. You may choose
    /// new targets for the copy."
    CopyTargetSpell { target: TargetSpec },
}

impl RampEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::PutLandFromHand { .. } => "PutLandFromHand",
            Self::PutChosenLand { .. } => "PutChosenLand",
            Self::SacrificeLandsThenSearch => "SacrificeLandsThenSearch",
            Self::SearchForSacrificedLands { .. } => "SearchForSacrificedLands",
            Self::SearchWithManaValueAtMostX { .. } => "SearchWithManaValueAtMostX",
            Self::ShuffleSourceIntoLibrary => "ShuffleSourceIntoLibrary",
            Self::PayManaOrLose { .. } => "PayManaOrLose",
            Self::PayManaElseLose { .. } => "PayManaElseLose",
            Self::LoseTheGame => "LoseTheGame",
            Self::DoesntUntapNextUntapStep { .. } => "DoesntUntapNextUntapStep",
            Self::UpToTargets { .. } => "UpToTargets",
            Self::DamageEachCreature { .. } => "DamageEachCreature",
            Self::IfColorSpent { .. } => "IfColorSpent",
            Self::Earthbend { .. } => "Earthbend",
            Self::ReturnToBattlefieldTapped { .. } => "ReturnToBattlefieldTapped",
            Self::CopyTargetSpell { .. } => "CopyTargetSpell",
            Self::UntapObject { .. } => "UntapObject",
            Self::UntapPermanent { .. } => "UntapPermanent",
            Self::PlayerExilesGraveyardCard { .. } => "PlayerExilesGraveyardCard",
            Self::ExileCard { .. } => "ExileCard",
        }
    }

    /// The target specs this effect names, and the effects nested in it
    /// that may name more.
    pub(in crate::game::effect) fn target_parts(&self) -> (Vec<&TargetSpec>, Vec<&Effect>) {
        match self {
            Self::DoesntUntapNextUntapStep { target }
            | Self::Earthbend { target, .. }
            | Self::CopyTargetSpell { target } => (vec![target], vec![]),
            Self::UpToTargets { effect, .. } | Self::IfColorSpent { effect, .. } => {
                (vec![], vec![effect])
            }
            Self::PutLandFromHand { .. }
            | Self::PutChosenLand { .. }
            | Self::SacrificeLandsThenSearch
            | Self::SearchForSacrificedLands { .. }
            | Self::SearchWithManaValueAtMostX { .. }
            | Self::ShuffleSourceIntoLibrary
            | Self::PayManaOrLose { .. }
            | Self::PayManaElseLose { .. }
            | Self::DamageEachCreature { .. }
            | Self::LoseTheGame
            | Self::UntapObject { .. }
            | Self::UntapPermanent { .. }
            | Self::PlayerExilesGraveyardCard { .. }
            | Self::ExileCard { .. }
            | Self::ReturnToBattlefieldTapped { .. } => (vec![], vec![]),
        }
    }

    pub(in crate::game::effect) fn target_parts_mut(
        &mut self,
    ) -> (Vec<&mut TargetSpec>, Vec<&mut Effect>) {
        match self {
            Self::DoesntUntapNextUntapStep { target }
            | Self::Earthbend { target, .. }
            | Self::CopyTargetSpell { target } => (vec![target], vec![]),
            Self::UpToTargets { effect, .. } | Self::IfColorSpent { effect, .. } => {
                (vec![], vec![effect])
            }
            Self::PutLandFromHand { .. }
            | Self::PutChosenLand { .. }
            | Self::SacrificeLandsThenSearch
            | Self::SearchForSacrificedLands { .. }
            | Self::SearchWithManaValueAtMostX { .. }
            | Self::ShuffleSourceIntoLibrary
            | Self::PayManaOrLose { .. }
            | Self::PayManaElseLose { .. }
            | Self::DamageEachCreature { .. }
            | Self::LoseTheGame
            | Self::UntapObject { .. }
            | Self::UntapPermanent { .. }
            | Self::PlayerExilesGraveyardCard { .. }
            | Self::ExileCard { .. }
            | Self::ReturnToBattlefieldTapped { .. } => (vec![], vec![]),
        }
    }
}

impl From<RampEffect> for Effect {
    fn from(effect: RampEffect) -> Self {
        ExtendedEffect::Ramp(effect).into()
    }
}
