use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec};
use crate::game::card::PlayerId;
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::mana::Color;
use crate::game::stack::SpellTarget;

/// Effects of the Burn deck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurnEffect {
    /// CR 603.2: "this creature deals damage to that player", where the
    /// player is the one the triggering event names. The ability binds
    /// `player` as it triggers.
    DamageThatPlayer {
        amount: BurnAmount,
        player: Option<PlayerId>,
    },
    /// CR 506.2, 701.20a: "defending player reveals the top card of their
    /// library. If it's a land card, that player puts it into their hand."
    DefenderRevealsTop,
    /// CR 603.2: "deals that much damage to target creature or
    /// planeswalker that player controls". `amount` is the damage of the
    /// event and `player` the player it was dealt to, both bound as the
    /// ability triggers. CR 608.2b: the target is illegal once another
    /// player controls it.
    DealThatMuchDamage {
        amount: u32,
        target: TargetSpec,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        player: Option<PlayerId>,
    },
    /// "Deals `amount` damage to target creature that player or that
    /// planeswalker's controller controls", where the player or
    /// planeswalker is the target at index `of_target`. CR 608.2b: the
    /// creature is an illegal target once another player controls it.
    DamageCreatureOf {
        amount: u32,
        creature: TargetSpec,
        of_target: usize,
    },
    /// "Deals `amount` damage to the target. It deals `raised` damage
    /// instead if that target has one of `colors`."
    DamageByTargetColor {
        target: TargetSpec,
        amount: u32,
        raised: u32,
        colors: Vec<Color>,
    },
    /// "Destroy the target. This spell deals `amount` damage to that
    /// permanent's controller."
    DestroyAndDamageController { target: TargetSpec, amount: u32 },
    /// CR 615.1: "The next time a source of your choice would deal damage
    /// to you this turn, prevent that damage. If damage is prevented this
    /// way, this spell deals that much damage to that source's controller."
    DeflectNextDamage,
    /// CR 119.7: "Your opponents can't gain life this turn."
    OpponentsCantGainLife,
    /// Internal: the answer to a choice one of these effects asked for.
    Answered {
        step: BurnStep,
        chosen: Vec<SpellTarget>,
    },
}

/// How much damage `BurnEffect::DamageThatPlayer` deals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurnAmount {
    Fixed(u32),
    /// The number of noncreature spells that player has cast this turn,
    /// counted as the ability resolves.
    NoncreatureSpellsCastThisTurn,
}

/// The choice a Burn effect waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurnStep {
    /// CR 609.7a: the source whose damage is prevented.
    DeflectedSource,
}

impl BurnEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::DamageThatPlayer { .. } => "DamageThatPlayer",
            Self::DefenderRevealsTop => "DefenderRevealsTop",
            Self::DealThatMuchDamage { .. } => "DealThatMuchDamage",
            Self::DamageCreatureOf { .. } => "DamageCreatureOf",
            Self::DamageByTargetColor { .. } => "DamageByTargetColor",
            Self::DestroyAndDamageController { .. } => "DestroyAndDamageController",
            Self::DeflectNextDamage => "DeflectNextDamage",
            Self::OpponentsCantGainLife => "OpponentsCantGainLife",
            Self::Answered { .. } => "BurnAnswered",
        }
    }

    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::DealThatMuchDamage { target, .. }
            | Self::DamageCreatureOf {
                creature: target, ..
            }
            | Self::DamageByTargetColor { target, .. }
            | Self::DestroyAndDamageController { target, .. } => vec![target],
            Self::DamageThatPlayer { .. }
            | Self::DefenderRevealsTop
            | Self::DeflectNextDamage
            | Self::OpponentsCantGainLife
            | Self::Answered { .. } => vec![],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::DealThatMuchDamage { target, .. }
            | Self::DamageCreatureOf {
                creature: target, ..
            }
            | Self::DamageByTargetColor { target, .. }
            | Self::DestroyAndDamageController { target, .. } => vec![target],
            Self::DamageThatPlayer { .. }
            | Self::DefenderRevealsTop
            | Self::DeflectNextDamage
            | Self::OpponentsCantGainLife
            | Self::Answered { .. } => vec![],
        }
    }
}

impl From<BurnEffect> for Effect {
    fn from(effect: BurnEffect) -> Self {
        ExtendedEffect::Burn(effect).into()
    }
}

/// CR 603.2: binds what the triggering event says to the effect: the player
/// who cast the spell, whose upkeep began or who was dealt damage, and the
/// damage dealt.
pub fn bind_burn_event(effect: &mut Effect, event: &GameEvent) {
    let Effect::Extended(extended) = effect else {
        return;
    };
    let ExtendedEffect::Burn(burn) = extended.as_mut() else {
        return;
    };
    match (burn, event) {
        (BurnEffect::DamageThatPlayer { player, .. }, _) => {
            if let Some(subject) = that_player(event) {
                *player = Some(subject.clone());
            }
        }
        (
            BurnEffect::DealThatMuchDamage {
                amount: bound,
                player,
                ..
            },
            GameEvent::DamageDealt { amount, .. },
        ) => {
            *bound = *amount;
            *player = that_player(event).cloned();
        }
        _ => {}
    }
}

fn that_player(event: &GameEvent) -> Option<&PlayerId> {
    match event {
        GameEvent::SpellCast { controller, .. } => Some(controller),
        GameEvent::PhaseStarted { active_player, .. } => Some(active_player),
        GameEvent::DamageDealt {
            target: DamageTarget::Player(player_id),
            ..
        } => Some(player_id),
        _ => None,
    }
}
