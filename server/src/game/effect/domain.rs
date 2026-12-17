use serde::{Deserialize, Serialize};

use super::extended::{ExtendedEffect, ObjectEpoch};
use super::{Effect, TargetSpec};

/// Effects of the Domain Zoo deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DomainEffect {
    /// CR 610.3: "Exile [target] until this permanent leaves the
    /// battlefield." The exiled card returns under its owner's control
    /// (CR 610.3c) when the source of the ability leaves. CR 610.3b:
    /// `source` is the permanent that triggered, and nothing is exiled
    /// once it has left the battlefield.
    ExileUntilSourceLeaves {
        target: TargetSpec,
        #[serde(default)]
        source: Option<ObjectEpoch>,
    },
}

impl DomainEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ExileUntilSourceLeaves { .. } => "ExileUntilSourceLeaves",
        }
    }

    /// The target the effect names, for the target visitors.
    pub fn target_slot(&self) -> &TargetSpec {
        match self {
            Self::ExileUntilSourceLeaves { target, .. } => target,
        }
    }

    pub fn target_slot_mut(&mut self) -> &mut TargetSpec {
        match self {
            Self::ExileUntilSourceLeaves { target, .. } => target,
        }
    }
}

impl From<DomainEffect> for Effect {
    fn from(effect: DomainEffect) -> Self {
        ExtendedEffect::Domain(effect).into()
    }
}
