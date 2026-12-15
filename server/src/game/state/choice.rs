use serde::{Deserialize, Serialize};

use crate::game::ability::AbilityCost;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::Effect;

/// A decision the game waits on before it continues.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingChoice {
    pub player_id: PlayerId,
    pub kind: ChoiceKind,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChoiceKind {
    YesNo { yes: ChoiceEffect, no: ChoiceEffect },
    PickOne { options: Vec<ChoiceOption> },
    ChooseObjects { count: u32, from: Vec<ObjectId> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChoiceEffect {
    /// Pays `costs`, then moves the object to the battlefield.
    EnterBattlefield {
        object_id: ObjectId,
        tapped: bool,
        costs: Vec<AbilityCost>,
    },
    ResolveEffect(Effect),
    Nothing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub label: String,
    pub effect: ChoiceEffect,
}
