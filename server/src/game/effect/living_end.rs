use serde::{Deserialize, Serialize};

use super::extended::{ExtendedEffect, ObjectEpoch};
use super::{Effect, PlayerSpec};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::counter::CounterType;
use crate::game::mana::Color;

const TIME: &str = "time";

/// CR 702.62a: the counter suspend uses.
pub fn time_counter() -> CounterType {
    CounterType::Named(TIME.into())
}

/// Effects of the cascade and graveyard decks: cascade, suspend, and the
/// mass zone changes of Living End.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LivingEndEffect {
    /// CR 702.85a: "exile cards from the top of your library until you
    /// exile a nonland card whose mana value is less than `mana_value`.
    /// You may cast it without paying its mana cost. Then put all cards
    /// exiled this way that weren't cast on the bottom of your library in
    /// a random order."
    Cascade { mana_value: u32 },
    /// Internal: the cards of `Cascade` that are still in exile go to the
    /// bottom of their owner's library in a random order.
    BottomExiled { cards: Vec<ObjectId> },
    /// CR 702.62a: the source is exiled with `time_counters` time counters.
    Suspend { time_counters: u32 },
    /// CR 702.62a: "remove a time counter from it. When the last is
    /// removed, you may cast it without paying its mana cost."
    RemoveTimeCounter,
    /// Internal: the controller may cast the suspended source from exile.
    CastSuspended,
    /// "Each player exiles all creature cards from their graveyard, then
    /// sacrifices all creatures they control, then puts all cards they
    /// exiled this way onto the battlefield."
    LivingEnd,
    /// Internal: a stored game can hold this step. It resolves as
    /// `BlinkEffect::ReturnExiled`, and no effect makes it.
    ReturnTogether { card: ObjectEpoch },
    /// Internal: a stored game can hold this step. It resolves as
    /// `EntryEffect::Finish`, and no effect makes it.
    FinishReturn,
    /// "`player` puts all the cards from their graveyard on the bottom of
    /// their library in a random order."
    GraveyardToBottom { player: PlayerSpec },
    /// "Look at the top `count` cards of your library. Put one of them into
    /// your hand and the other into your graveyard."
    LookOneToHandRestToGraveyard { count: u32 },
    /// Internal: `hand` goes to the hand and `graveyard` to the graveyard.
    SplitLooked {
        hand: ObjectId,
        graveyard: Vec<ObjectId>,
    },
    /// "Search `player`'s library for a creature card and put that card onto
    /// the battlefield under your control. Then that player shuffles."
    StealCreatureFromLibrary { player: PlayerSpec },
    /// Internal: the creature card chosen by `StealCreatureFromLibrary`.
    PutStolenCreature { object_id: ObjectId },
    /// Internal: the library of `player_id` is shuffled.
    ShuffleLibrary { player_id: PlayerId },
    /// "[effect] if at least `amount` mana of `color` was spent to cast
    /// this spell", such as "if {G}{G} was spent to cast it". CR 603.4: a
    /// triggered ability checks it as it triggers.
    IfColorSpentAtLeast {
        color: Color,
        amount: u32,
        effect: Box<Effect>,
    },
    /// "Discard `count` cards. When you discard one or more nonland cards
    /// this way, tap up to that many target creatures and put a stun
    /// counter on each of them."
    DiscardThenStun { count: u32 },
    /// Internal: counts the nonland cards that reached the graveyard since
    /// `before` and makes the reflexive trigger that stuns that many.
    StunForDiscarded { before: Vec<ObjectId> },
}

impl LivingEndEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Cascade { .. } => "Cascade",
            Self::BottomExiled { .. } => "BottomExiled",
            Self::Suspend { .. } => "Suspend",
            Self::RemoveTimeCounter => "RemoveTimeCounter",
            Self::CastSuspended => "CastSuspended",
            Self::LivingEnd => "LivingEnd",
            Self::ReturnTogether { .. } => "ReturnTogether",
            Self::FinishReturn => "FinishReturn",
            Self::GraveyardToBottom { .. } => "GraveyardToBottom",
            Self::LookOneToHandRestToGraveyard { .. } => "LookOneToHandRestToGraveyard",
            Self::SplitLooked { .. } => "SplitLooked",
            Self::StealCreatureFromLibrary { .. } => "StealCreatureFromLibrary",
            Self::PutStolenCreature { .. } => "PutStolenCreature",
            Self::ShuffleLibrary { .. } => "ShuffleLibrary",
            Self::IfColorSpentAtLeast { .. } => "IfColorSpentAtLeast",
            Self::DiscardThenStun { .. } => "DiscardThenStun",
            Self::StunForDiscarded { .. } => "StunForDiscarded",
        }
    }

    /// The players the effect names and the effects nested in it, for the
    /// target visitors.
    pub fn target_parts(&self) -> (Option<&PlayerSpec>, Option<&Effect>) {
        match self {
            Self::GraveyardToBottom { player } | Self::StealCreatureFromLibrary { player } => {
                (Some(player), None)
            }
            Self::IfColorSpentAtLeast { effect, .. } => (None, Some(effect)),
            _ => (None, None),
        }
    }

    pub fn target_parts_mut(&mut self) -> (Option<&mut PlayerSpec>, Option<&mut Effect>) {
        match self {
            Self::GraveyardToBottom { player } | Self::StealCreatureFromLibrary { player } => {
                (Some(player), None)
            }
            Self::IfColorSpentAtLeast { effect, .. } => (None, Some(effect)),
            _ => (None, None),
        }
    }
}

impl From<LivingEndEffect> for Effect {
    fn from(effect: LivingEndEffect) -> Self {
        ExtendedEffect::LivingEnd(effect).into()
    }
}
