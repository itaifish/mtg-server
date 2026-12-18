use serde::{Deserialize, Serialize};

use super::extended::{ExtendedEffect, ObjectEpoch};
use super::{Effect, Filter, TargetSpec};
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;

/// The option of Fallaji Archaeologist's choice that keeps no card.
pub const COUNTER_OPTION: &str = "Put a +1/+1 counter on this creature";

/// CR 205.2a: the card types a card in a deck can have, in the order Atraxa,
/// Grand Unifier names them, with kindred (`Tribal`, CR 308) placed in
/// alphabetical order as CR 205.2a lists it.
pub const CARD_TYPES_IN_ORDER: [CardType; 9] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Tribal,
    CardType::Land,
    CardType::Planeswalker,
    CardType::Sorcery,
];

/// Effects of the reanimator deck: a creature card returned from a
/// graveyard for a turn, a mill that keeps one card, and a reveal that keeps
/// one card of each type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReanimatorEffect {
    /// "Return [target] from your graveyard to the battlefield. That
    /// creature gains haste. Exile it at the beginning of the next end
    /// step." CR 603.7: the exile is a delayed triggered ability.
    ReturnWithHasteUntilEndStep { target: TargetSpec },
    /// Internal: haste and the delayed exile for the card that came back.
    BindReturned { card_id: ObjectId },
    /// CR 614.1c: "Return [target] from your graveyard to the battlefield
    /// with a `counter` counter on it."
    ReturnWithCounter {
        target: TargetSpec,
        counter: CounterType,
    },
    /// "Mill `count` cards. You may put a card that matches `filters` from
    /// among the cards milled this way into your hand. If you don't, put a
    /// +1/+1 counter on this creature."
    MillMayTakeElseCounter { count: u32, filters: Vec<Filter> },
    /// Internal: the milled card the controller chose goes to their hand.
    TakeMilled { card_id: ObjectId },
    /// "Reveal the top `count` cards of your library. For each card type,
    /// you may put a card of that type from among the revealed cards into
    /// your hand. Put the rest on the bottom of your library in a random
    /// order."
    RevealKeepOneOfEachType { count: u32 },
    /// Internal: the choice for the card type at `stage` of
    /// `CARD_TYPES_IN_ORDER`, among the `revealed` cards still in the
    /// library.
    KeepOfType {
        revealed: Vec<ObjectId>,
        stage: usize,
    },
    /// "Exile that card", for the graveyard card a creature entered as a
    /// copy of. CR 400.7: a card that left the graveyard since stays where
    /// it is.
    ExileCopiedCard { card: ObjectEpoch },
}

impl ReanimatorEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ReturnWithHasteUntilEndStep { .. } => "ReturnWithHasteUntilEndStep",
            Self::BindReturned { .. } => "BindReturned",
            Self::ReturnWithCounter { .. } => "ReturnWithCounter",
            Self::MillMayTakeElseCounter { .. } => "MillMayTakeElseCounter",
            Self::TakeMilled { .. } => "TakeMilled",
            Self::RevealKeepOneOfEachType { .. } => "RevealKeepOneOfEachType",
            Self::KeepOfType { .. } => "KeepOfType",
            Self::ExileCopiedCard { .. } => "ExileCopiedCard",
        }
    }

    /// The target the effect names, for the target visitors.
    pub fn target_slot(&self) -> Option<&TargetSpec> {
        match self {
            Self::ReturnWithHasteUntilEndStep { target }
            | Self::ReturnWithCounter { target, .. } => Some(target),
            Self::BindReturned { .. }
            | Self::MillMayTakeElseCounter { .. }
            | Self::TakeMilled { .. }
            | Self::RevealKeepOneOfEachType { .. }
            | Self::KeepOfType { .. }
            | Self::ExileCopiedCard { .. } => None,
        }
    }

    pub fn target_slot_mut(&mut self) -> Option<&mut TargetSpec> {
        match self {
            Self::ReturnWithHasteUntilEndStep { target }
            | Self::ReturnWithCounter { target, .. } => Some(target),
            Self::BindReturned { .. }
            | Self::MillMayTakeElseCounter { .. }
            | Self::TakeMilled { .. }
            | Self::RevealKeepOneOfEachType { .. }
            | Self::KeepOfType { .. }
            | Self::ExileCopiedCard { .. } => None,
        }
    }
}

impl From<ReanimatorEffect> for Effect {
    fn from(effect: ReanimatorEffect) -> Self {
        ExtendedEffect::Reanimator(effect).into()
    }
}
