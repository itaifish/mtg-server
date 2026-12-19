use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec};
use crate::game::card::ObjectId;
use crate::game::stack::SpellTarget;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BelcherEffect {
    /// CR 701.20a
    RevealUntilLandDealDamage { target: TargetSpec },
    /// CR 115.7
    RetargetToSource { spell: TargetSpec },
    /// CR 107.3, 118.9
    CounterIfManaValueIsX { spell: TargetSpec },
    /// CR 701.26a
    TapAllCreaturesThenStun { player: TargetSpec },
    /// CR 122.1d
    StunUpToX { tapped: Vec<ObjectId> },
    /// CR 702.175a: offspring creates a 1/1 token copy of the creature.
    OffspringCopy,
    /// CR 107.3
    ReturnIfManaValueAtMostX { target: TargetSpec },
    /// Goblin Charbelcher: "put the revealed cards on the bottom of your
    /// library in any order".
    BottomInChosenOrder { cards: Vec<ObjectId> },
    Answered {
        step: BelcherStep,
        chosen: Vec<SpellTarget>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BelcherStep {
    Stun,
    BottomOrder,
}

impl BelcherEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::RevealUntilLandDealDamage { .. } => "RevealUntilLandDealDamage",
            Self::RetargetToSource { .. } => "RetargetToSource",
            Self::CounterIfManaValueIsX { .. } => "CounterIfManaValueIsX",
            Self::TapAllCreaturesThenStun { .. } => "TapAllCreaturesThenStun",
            Self::StunUpToX { .. } => "StunUpToX",
            Self::OffspringCopy => "OffspringCopy",
            Self::ReturnIfManaValueAtMostX { .. } => "ReturnIfManaValueAtMostX",
            Self::BottomInChosenOrder { .. } => "BottomInChosenOrder",
            Self::Answered { .. } => "BelcherAnswered",
        }
    }

    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::RevealUntilLandDealDamage { target }
            | Self::ReturnIfManaValueAtMostX { target } => vec![target],
            Self::RetargetToSource { spell } | Self::CounterIfManaValueIsX { spell } => {
                vec![spell]
            }
            Self::TapAllCreaturesThenStun { player } => vec![player],
            Self::StunUpToX { .. }
            | Self::OffspringCopy
            | Self::BottomInChosenOrder { .. }
            | Self::Answered { .. } => vec![],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::RevealUntilLandDealDamage { target }
            | Self::ReturnIfManaValueAtMostX { target } => vec![target],
            Self::RetargetToSource { spell } | Self::CounterIfManaValueIsX { spell } => {
                vec![spell]
            }
            Self::TapAllCreaturesThenStun { player } => vec![player],
            Self::StunUpToX { .. }
            | Self::OffspringCopy
            | Self::BottomInChosenOrder { .. }
            | Self::Answered { .. } => vec![],
        }
    }
}

impl From<BelcherEffect> for Effect {
    fn from(effect: BelcherEffect) -> Self {
        ExtendedEffect::Belcher(effect).into()
    }
}
