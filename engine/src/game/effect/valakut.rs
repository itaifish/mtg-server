use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec};
use crate::game::event::GameEvent;

/// Effects of the Gruul Valakut deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValakutEffect {
    /// CR 701.23: "Whenever this creature is dealt damage, you may
    /// search your library for up to that many land cards, put them onto
    /// the battlefield tapped, then shuffle." `amount` is the damage of the
    /// event, bound as the ability triggers.
    SearchLandsForDamage { amount: u32 },
}

impl ValakutEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::SearchLandsForDamage { .. } => "SearchLandsForDamage",
        }
    }

    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::SearchLandsForDamage { .. } => vec![],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::SearchLandsForDamage { .. } => vec![],
        }
    }
}

impl From<ValakutEffect> for Effect {
    fn from(effect: ValakutEffect) -> Self {
        ExtendedEffect::Valakut(effect).into()
    }
}

/// CR 603.2: binds the damage of the event that triggered the ability, so
/// "that many" reads the amount dealt.
pub fn bind_damage_amount(effect: &mut Effect, event: &GameEvent) {
    let GameEvent::DamageDealt { amount, .. } = event else {
        return;
    };
    if let Effect::Extended(extended) = effect {
        if let ExtendedEffect::Valakut(ValakutEffect::SearchLandsForDamage { amount: bound }) =
            extended.as_mut()
        {
            *bound = *amount;
        }
    }
}
