use serde::{Deserialize, Serialize};

use super::extended::{ExtendedCondition, ExtendedEffect, ObjectEpoch, ObjectRef};
use super::{Condition, Effect, TargetSpec};
use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::{ObjectId, PlayerId};
use crate::game::stack::SpellTarget;

const EXILED_FROM_HAND: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PonzaEffect {
    /// "Reveal cards from the top of your library until you reveal an
    /// artifact card. Put that card onto the battlefield and the rest on
    /// the bottom of your library in a random order. This spell deals
    /// damage to you equal to the number of cards revealed this way."
    RevealUntilArtifact,
    /// "Shuffle your library, then exile cards from the top of your library
    /// until you exile a nonland card. That nonland card gains [the
    /// ability whose effect is `CopySourceMayCast`]."
    ShuffleThenExileUntilNonland,
    /// CR 707.12: "Create a copy of this card. You may cast the copy."
    CopySourceMayCast,
    /// Internal: makes the copy of `card` and starts to cast it with the
    /// targets chosen so far.
    CastCopyOf {
        card: ObjectEpoch,
        targets: Vec<SpellTarget>,
    },
    /// CR 701.19c: "Destroy [target]. They can't be regenerated."
    DestroyWithoutRegeneration { target: TargetSpec },
    /// CR 702.21a, 118.12a: counters the spell or ability unless its
    /// controller pays `life` life.
    CounterUnlessPaysLife { entry: ObjectRef, life: u32 },
    /// Internal: the step of `CounterUnlessPaysLife` after the player said
    /// yes. Pays `life`, or counters `entry` when the life can't be paid.
    PayLifeOrCounter {
        player: PlayerId,
        life: u32,
        entry: ObjectId,
    },
}

impl PonzaEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::RevealUntilArtifact => "RevealUntilArtifact",
            Self::ShuffleThenExileUntilNonland => "ShuffleThenExileUntilNonland",
            Self::CopySourceMayCast => "CopySourceMayCast",
            Self::CastCopyOf { .. } => "CastCopyOf",
            Self::DestroyWithoutRegeneration { .. } => "DestroyWithoutRegeneration",
            Self::CounterUnlessPaysLife { .. } => "CounterUnlessPaysLife",
            Self::PayLifeOrCounter { .. } => "PayLifeOrCounter",
        }
    }

    pub fn target_slot(&self) -> Option<&TargetSpec> {
        match self {
            Self::DestroyWithoutRegeneration { target } => Some(target),
            Self::CounterUnlessPaysLife {
                entry: ObjectRef::Spec(spec),
                ..
            } => Some(spec),
            _ => None,
        }
    }

    pub fn target_slot_mut(&mut self) -> Option<&mut TargetSpec> {
        match self {
            Self::DestroyWithoutRegeneration { target } => Some(target),
            Self::CounterUnlessPaysLife {
                entry: ObjectRef::Spec(spec),
                ..
            } => Some(spec),
            _ => None,
        }
    }
}

/// "Exile a card from your hand: Create a copy of this card. You may cast
/// the copy. Activate only during your turn and only if this card is
/// exiled." CR 602.5: the restriction stops the activation. CR 400.7: the
/// card has it while it is the object that entered exile with
/// `zone_timestamp`.
pub fn copy_from_exile_ability(zone_timestamp: u64) -> ActivatedAbility {
    ActivatedAbility::on_stack(
        vec![AbilityCost::ExileFromHand(EXILED_FROM_HAND)],
        PonzaEffect::CopySourceMayCast.into(),
    )
    .only_if(Condition::Extended(
        ExtendedCondition::YourTurnWhileSourceExiledAt(zone_timestamp),
    ))
}

/// CR 707.2: an ability that an effect gave the card is not copied.
pub fn is_copy_from_exile_ability(ability: &ActivatedAbility) -> bool {
    matches!(
        &ability.effect,
        AbilityEffect::Effect(effect)
            if **effect == Effect::from(PonzaEffect::CopySourceMayCast)
    )
}

impl From<PonzaEffect> for Effect {
    fn from(effect: PonzaEffect) -> Self {
        ExtendedEffect::Ponza(effect).into()
    }
}
