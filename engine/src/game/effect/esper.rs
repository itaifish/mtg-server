use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec, TokenDefinition};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::mana::ManaCost;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EsperEffect {
    /// CR 701.6a: counter the target spell. Its controller creates `token`,
    /// also when the spell can't be countered (CR 101.2).
    CounterThenControllerCreates {
        spell: TargetSpec,
        token: Box<TokenDefinition>,
    },
    /// CR 118.12a, 614.1a: counter the target spell unless its controller
    /// pays `cost`. A spell countered this way is exiled.
    CounterUnlessPaysExiling { spell: TargetSpec, cost: ManaCost },
    /// CR 118.12a: the step of `CounterUnlessPaysExiling` after the player
    /// chose to pay. Pays `cost`, or counters `entry` and exiles it when the
    /// mana is not there.
    PayOrExile {
        player: PlayerId,
        cost: ManaCost,
        entry: ObjectId,
    },
}

impl EsperEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::CounterThenControllerCreates { .. } => "CounterThenControllerCreates",
            Self::CounterUnlessPaysExiling { .. } => "CounterUnlessPaysExiling",
            Self::PayOrExile { .. } => "PayOrExile",
        }
    }

    pub fn target_slot(&self) -> Option<&TargetSpec> {
        match self {
            Self::CounterThenControllerCreates { spell, .. }
            | Self::CounterUnlessPaysExiling { spell, .. } => Some(spell),
            Self::PayOrExile { .. } => None,
        }
    }

    pub fn target_slot_mut(&mut self) -> Option<&mut TargetSpec> {
        match self {
            Self::CounterThenControllerCreates { spell, .. }
            | Self::CounterUnlessPaysExiling { spell, .. } => Some(spell),
            Self::PayOrExile { .. } => None,
        }
    }
}

impl From<EsperEffect> for Effect {
    fn from(effect: EsperEffect) -> Self {
        ExtendedEffect::Esper(effect).into()
    }
}
