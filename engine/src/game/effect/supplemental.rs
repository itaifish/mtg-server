use serde::{Deserialize, Serialize};

use super::extended::ObjectAction;
use super::{Effect, Filter, PlayerSpec, TargetKind, TargetSpec};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::mana::ManaCost;

/// Effects in which a player other than the controller chooses, or in
/// which a cost is paid with mana as the effect resolves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupplementalEffect {
    /// "Destroy target creature if it has mana value N or less."
    DestroyIfManaValueAtMost { target: TargetSpec, limit: u32 },
    /// CR 701.21a, 608.2d: each player `chooser` names chooses one
    /// permanent they control among `candidates`, and `action` happens to
    /// it.
    ChooseControlledPermanent {
        chooser: PlayerSpec,
        candidates: PermanentChoice,
        action: ObjectAction,
    },
    /// The step of `ChooseControlledPermanent` for the players that are
    /// left, in order.
    ChooseControlledPermanentFor {
        players: Vec<PlayerId>,
        candidates: PermanentChoice,
        action: ObjectAction,
    },
    /// "You may pay [mana]. If you do, [effect]."
    MayPayMana { cost: ManaCost, then: Effect },
    /// The step of `MayPayMana` after the player said yes.
    PayManaThen { cost: ManaCost, then: Effect },
    /// CR 500.8: "After this phase, there is an additional combat phase."
    AdditionalCombatPhase,
    /// CR 114.1: the controller gets an emblem with `abilities`.
    CreateEmblem {
        abilities: Vec<crate::game::ability::StaticAbility>,
    },
    /// CR 702.49a: put the source onto the battlefield tapped and
    /// attacking.
    Ninjutsu,
    /// CR 702.153a: casualty's copy of a spell.
    CasualtyCopy {
        spell: ObjectId,
        targets: Vec<crate::game::stack::SpellTarget>,
        x: u32,
        power: u32,
    },
    /// CR 701.21a: "Separate all permanents target player controls into
    /// two piles."
    LilianaPiles { player: PlayerSpec },
    /// "Each opponent loses N life unless they discard a card. If you
    /// control a Demon or Devil, you gain N life."
    EachOpponentLoseLifeUnlessDiscard { amount: u32, gain: u32 },
    /// The remaining opponents of `EachOpponentLoseLifeUnlessDiscard`.
    LoseLifeUnlessDiscardForEach {
        players: Vec<PlayerId>,
        amount: u32,
        gain: u32,
        controller: PlayerId,
    },
}

/// The permanents a player chooses from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermanentChoice {
    /// A permanent the player controls that passes every filter.
    Matching(Vec<Filter>),
    /// A permanent with the greatest mana value among the permanents the
    /// player controls that pass every filter.
    GreatestManaValue(Vec<Filter>),
}

impl SupplementalEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::DestroyIfManaValueAtMost { .. } => "DestroyIfManaValueAtMost",
            Self::ChooseControlledPermanent { .. } => "ChooseControlledPermanent",
            Self::ChooseControlledPermanentFor { .. } => "ChooseControlledPermanentFor",
            Self::MayPayMana { .. } => "MayPayMana",
            Self::PayManaThen { .. } => "PayManaThen",
            Self::AdditionalCombatPhase => "AdditionalCombatPhase",
            Self::CreateEmblem { .. } => "CreateEmblem",
            Self::Ninjutsu => "Ninjutsu",
            Self::CasualtyCopy { .. } => "CasualtyCopy",
            Self::LilianaPiles { .. } => "LilianaPiles",
            Self::EachOpponentLoseLifeUnlessDiscard { .. } => "EachOpponentLoseLifeUnlessDiscard",
            Self::LoseLifeUnlessDiscardForEach { .. } => "LoseLifeUnlessDiscardForEach",
        }
    }

    /// CR 115.1: the place in this effect that names a target, if it has
    /// one.
    pub(super) fn target_slot(&mut self) -> Option<SupplementalSlot<'_>> {
        match self {
            Self::DestroyIfManaValueAtMost { target, .. } => Some(SupplementalSlot::Object(target)),
            Self::ChooseControlledPermanent { chooser, .. } => {
                Some(SupplementalSlot::Player(chooser))
            }
            Self::ChooseControlledPermanentFor { .. }
            | Self::MayPayMana { .. }
            | Self::PayManaThen { .. }
            | Self::AdditionalCombatPhase
            | Self::CreateEmblem { .. }
            | Self::Ninjutsu
            | Self::CasualtyCopy { .. } => None,
            Self::LilianaPiles { player } => Some(SupplementalSlot::Player(player)),
            Self::EachOpponentLoseLifeUnlessDiscard { .. }
            | Self::LoseLifeUnlessDiscardForEach { .. } => None,
        }
    }

    /// CR 115.1: calls `visit` with the index and the legal kinds of the
    /// target this effect names.
    pub(super) fn for_each_target(&self, visit: &mut impl FnMut(usize, &[TargetKind])) {
        match self.clone().target_slot() {
            Some(SupplementalSlot::Object(target)) => super::visit_target_spec(target, visit),
            Some(SupplementalSlot::Player(player)) => super::visit_player_spec(player, visit),
            None => {}
        }
    }
}

pub(super) enum SupplementalSlot<'a> {
    Object(&'a mut TargetSpec),
    Player(&'a mut PlayerSpec),
}

impl From<SupplementalEffect> for Effect {
    fn from(effect: SupplementalEffect) -> Self {
        super::extended::ExtendedEffect::Supplemental(effect).into()
    }
}
