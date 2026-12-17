use serde::{Deserialize, Serialize};

use super::extended::{ExtendedEffect, ObjectEpoch};
use super::{Effect, LibraryFilter, TargetSpec};
use crate::game::card::ObjectId;
use crate::game::stack::SpellTarget;

/// Effects of the blink decks: a permanent that leaves and comes back as a
/// new object, rebound, cards exiled with a permanent, and adapt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlinkEffect {
    /// "Exile [target], then return it to the battlefield under its
    /// owner's control." CR 400.7: it comes back as a new object.
    Flicker { target: TargetSpec },
    /// "Exile [target]. Return that card to the battlefield under its
    /// owner's control at the beginning of the next end step." CR 603.7:
    /// the return is a delayed triggered ability. With `reward_source`,
    /// the source gets a +1/+1 counter if the card entered under the
    /// control of the ability's controller.
    ExileUntilEndStep {
        target: TargetSpec,
        reward_source: bool,
    },
    /// Internal: the delayed return of `ExileUntilEndStep`. CR 400.7: it
    /// does nothing to a card that left exile since.
    ReturnExiled {
        card: ObjectEpoch,
        reward: Option<ObjectEpoch>,
    },
    /// Internal: the +1/+1 counter for a card that came back under the
    /// control of the ability's controller.
    RewardReturn {
        card_id: ObjectId,
        reward: ObjectEpoch,
    },
    /// CR 702.88a: "you may cast this card from exile without paying its
    /// mana cost", for the card that rebound exiled.
    ReboundCast { card: ObjectEpoch },
    /// Internal: CR 601.2c: casts the exiled card with the targets chosen
    /// so far, or asks for the next one.
    CastExiledFree {
        card_id: ObjectId,
        targets: Vec<SpellTarget>,
        /// CR 702.85a: the resulting spell's mana value must be less than
        /// this.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana_value_below: Option<u32>,
    },
    /// "You may return a [filter] card from your graveyard to your hand."
    /// The card matches at least one of `any_of`.
    MayReturnFromGraveyard { any_of: Vec<LibraryFilter> },
    /// CR 607.2a: exiles the target card, linked to the source of the
    /// ability ("a card exiled with this creature").
    ExileLinked { target: TargetSpec },
    /// CR 701.46a: "Adapt N" means "If this permanent has no +1/+1
    /// counters on it, put N +1/+1 counters on it."
    Adapt { count: u32 },
    /// "Put a creature card exiled with this creature onto the battlefield
    /// under your control with a finality counter on it. It gains haste.
    /// Sacrifice it at the beginning of the next end step."
    ReturnLinkedCreature,
    /// Internal: the card chosen for `ReturnLinkedCreature`.
    ReturnLinkedChosen { card_id: ObjectId },
    /// Internal: the finality counter, haste, and the sacrifice at the
    /// beginning of the next end step for the card that came back.
    BindReturnedCreature { card_id: ObjectId },
}

impl BlinkEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Flicker { .. } => "Flicker",
            Self::ExileUntilEndStep { .. } => "ExileUntilEndStep",
            Self::ReturnExiled { .. } => "ReturnExiled",
            Self::RewardReturn { .. } => "RewardReturn",
            Self::ReboundCast { .. } => "ReboundCast",
            Self::CastExiledFree { .. } => "CastExiledFree",
            Self::MayReturnFromGraveyard { .. } => "MayReturnFromGraveyard",
            Self::ExileLinked { .. } => "ExileLinked",
            Self::Adapt { .. } => "Adapt",
            Self::ReturnLinkedCreature => "ReturnLinkedCreature",
            Self::ReturnLinkedChosen { .. } => "ReturnLinkedChosen",
            Self::BindReturnedCreature { .. } => "BindReturnedCreature",
        }
    }

    /// CR 115.1: the place in this effect that names a target, if it has
    /// one.
    pub(super) fn target_slot(&mut self) -> Option<&mut TargetSpec> {
        match self {
            Self::Flicker { target }
            | Self::ExileUntilEndStep { target, .. }
            | Self::ExileLinked { target } => Some(target),
            Self::ReturnExiled { .. }
            | Self::RewardReturn { .. }
            | Self::ReboundCast { .. }
            | Self::CastExiledFree { .. }
            | Self::MayReturnFromGraveyard { .. }
            | Self::Adapt { .. }
            | Self::ReturnLinkedCreature
            | Self::ReturnLinkedChosen { .. }
            | Self::BindReturnedCreature { .. } => None,
        }
    }
}

impl From<BlinkEffect> for Effect {
    fn from(effect: BlinkEffect) -> Self {
        ExtendedEffect::Blink(effect).into()
    }
}
