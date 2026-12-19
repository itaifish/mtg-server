use serde::{Deserialize, Deserializer, Serialize};

use super::extended::{ExtendedEffect, ObjectRef};
use super::{Effect, PlayerSpec, TargetSpec, TokenDefinition};
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::stack::SpellTarget;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolboxEffect {
    /// "Return this card from your graveyard to the battlefield", with
    /// `counter` on it when one is named (CR 702.93a). CR 400.7: it does
    /// nothing when the source is no longer the object `epoch` names.
    ReturnSourceFromGraveyard {
        counter: Option<CounterType>,
        #[serde(default)]
        epoch: Option<u64>,
    },
    /// CR 603.6a: return the target cards that are still in a graveyard to
    /// the battlefield at the same time, under the control of the effect's
    /// controller.
    ReturnToBattlefield { targets: Vec<TargetSpec> },
    /// Internal: put the card onto the battlefield under the control of the
    /// effect's controller, if it is still in a graveyard.
    ReturnCard { card_id: ObjectId },
    /// CR 701.34a
    Proliferate,
    /// CR 701.54a
    RingTemptsYou,
    /// CR 701.54c: the controller of `creature` sacrifices it at end of
    /// combat.
    SacrificeAtEndOfCombat { creature: ObjectRef },
    /// Birthing Ritual: look at the top `look` cards, then the sacrifice
    /// and the creature card it pays for.
    BirthingRitual { look: u32 },
    /// CR 603.12: "You may sacrifice a creature. When you do, [then]."
    MaySacrificeCreature {
        then: Box<Effect>,
        description: String,
    },
    /// Create `token`, then mill a card. A card with `subtype` milled this
    /// way puts a loyalty counter on the source and repeats the process.
    TokenThenMill {
        token: Box<TokenDefinition>,
        subtype: String,
    },
    /// Internal: the mill of `TokenThenMill`.
    MillThenRepeat {
        token: Box<TokenDefinition>,
        subtype: String,
    },
    /// Each player `player` names loses life equal to the number of
    /// creature cards in the controller's graveyard.
    LoseLifePerCreatureCardInGraveyard { player: PlayerSpec },
    /// CR 607.2a: exile the target, linked to the source of the ability.
    ExileLinked { target: TargetSpec },
    /// CR 607.2a: the owner of each card exiled with the source creates an
    /// X/X `token`, where X is the mana value of the card.
    TokenForExiled { token: Box<TokenDefinition> },
    /// Internal: the answer to a decision of one of these effects.
    Answered {
        #[serde(deserialize_with = "deserialize_toolbox_step")]
        step: ToolboxStep,
        chosen: Vec<SpellTarget>,
    },
}

/// The decision a toolbox effect waits on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolboxStep {
    /// CR 701.34a: the permanents and players that get counters.
    Proliferate,
    /// CR 701.54a: the creature that becomes the Ring-bearer.
    RingBearer,
    /// Birthing Ritual: the creature to sacrifice. `looked` holds the
    /// cards the player looked at.
    RitualSacrifice { looked: Vec<ObjectId> },
    /// Birthing Ritual: the creature card to put onto the battlefield.
    /// `looked` holds the cards the player looked at.
    RitualPut { looked: Vec<ObjectId> },
    /// The creature sacrificed for `MaySacrificeCreature`.
    SacrificeForTrigger {
        then: Box<Effect>,
        description: String,
    },
}

/// The shape of a stored `ToolboxStep`. Older stored games hold
/// `RitualPut` as a unit variant, which reads as `RitualPut` with no
/// looked-at cards.
#[derive(Deserialize)]
#[serde(untagged)]
enum StoredToolboxStep {
    Step(ToolboxStep),
    Legacy(LegacyToolboxStep),
}

#[derive(Deserialize)]
enum LegacyToolboxStep {
    RitualPut,
}

pub(crate) fn deserialize_toolbox_step<'de, D>(deserializer: D) -> Result<ToolboxStep, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(match StoredToolboxStep::deserialize(deserializer)? {
        StoredToolboxStep::Step(step) => step,
        StoredToolboxStep::Legacy(LegacyToolboxStep::RitualPut) => {
            ToolboxStep::RitualPut { looked: vec![] }
        }
    })
}

impl ToolboxEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ReturnSourceFromGraveyard { .. } => "ReturnSourceFromGraveyard",
            Self::ReturnToBattlefield { .. } => "ReturnToBattlefield",
            Self::ReturnCard { .. } => "ReturnCard",
            Self::Proliferate => "Proliferate",
            Self::RingTemptsYou => "RingTemptsYou",
            Self::SacrificeAtEndOfCombat { .. } => "SacrificeAtEndOfCombat",
            Self::BirthingRitual { .. } => "BirthingRitual",
            Self::MaySacrificeCreature { .. } => "MaySacrificeCreature",
            Self::TokenThenMill { .. } => "TokenThenMill",
            Self::MillThenRepeat { .. } => "MillThenRepeat",
            Self::LoseLifePerCreatureCardInGraveyard { .. } => "LoseLifePerCreatureCardInGraveyard",
            Self::ExileLinked { .. } => "ExileLinked",
            Self::TokenForExiled { .. } => "TokenForExiled",
            Self::Answered { .. } => "ToolboxAnswered",
        }
    }

    /// The targets the effect names, for the target visitors.
    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::ReturnToBattlefield { targets } => targets.iter().collect(),
            Self::ExileLinked { target } => vec![target],
            _ => vec![],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::ReturnToBattlefield { targets } => targets.iter_mut().collect(),
            Self::ExileLinked { target } => vec![target],
            _ => vec![],
        }
    }

    /// The player the effect names, for the target visitors.
    pub fn player_slot(&self) -> Option<&PlayerSpec> {
        match self {
            Self::LoseLifePerCreatureCardInGraveyard { player } => Some(player),
            _ => None,
        }
    }

    pub fn player_slot_mut(&mut self) -> Option<&mut PlayerSpec> {
        match self {
            Self::LoseLifePerCreatureCardInGraveyard { player } => Some(player),
            _ => None,
        }
    }
}

impl From<ToolboxEffect> for Effect {
    fn from(effect: ToolboxEffect) -> Self {
        ExtendedEffect::Toolbox(effect).into()
    }
}
