use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EldraziEffect {
    /// CR 608.2h: "[target] gains haste and gets +X/+0 until end of turn,
    /// where X is [count]", with X counted as the ability resolves.
    HasteAndPowerByCount { target: TargetSpec, count: Value },
}

impl EldraziEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::HasteAndPowerByCount { .. } => "HasteAndPowerByCount",
        }
    }

    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::HasteAndPowerByCount { target, .. } => vec![target],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::HasteAndPowerByCount { target, .. } => vec![target],
        }
    }
}

impl From<EldraziEffect> for Effect {
    fn from(effect: EldraziEffect) -> Self {
        ExtendedEffect::Eldrazi(effect).into()
    }
}
