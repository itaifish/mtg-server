use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::{Effect, TargetSpec};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::mana::Color;
use crate::game::stack::SpellTarget;
use crate::game::zone::ZoneType;

/// CR 701.40a: a manifested card is a 2/2 creature.
const FACE_DOWN_SIZE: i32 = 2;
/// CR 708.2: a face-down permanent has no name. The client shows this.
pub const FACE_DOWN_NAME: &str = "Face-down creature";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AllosaurusEffect {
    /// "Search your library for a creature card with mana value X or less,
    /// where X is `plus` plus the sacrificed creature's mana value", or
    /// with mana value equal to that sum when `exact` is set. The card is
    /// put onto the battlefield with `counter` on it when one is named,
    /// then the library is shuffled.
    SearchBySacrificedManaValue {
        plus: u32,
        exact: bool,
        counter: Option<CounterType>,
    },
    /// CR 608.2n: "Exile [this spell]" as its last instruction, so it goes
    /// to exile in place of its owner's graveyard.
    ExileSourceSpell,
    /// "Put any number of creature cards from your hand onto the
    /// battlefield."
    PutCreaturesFromHand,
    /// "You may sacrifice another creature. If you do, you gain X life and
    /// draw X cards, where X is that creature's power."
    MaySacrificeAnotherForPower,
    /// "[Target] gains haste and gets +X/+X until end of turn, where X is
    /// that creature's power."
    HasteAndPumpByPower {
        target: TargetSpec,
    },
    /// Planar Genesis: look at the top `look` cards. A land card from among
    /// them may go onto the battlefield tapped. If none does, a card from
    /// among them goes to the hand. The rest go on the bottom in a random
    /// order.
    LandOrCardFromTop {
        look: u32,
    },
    /// "deals X damage divided as you choose among any number of target
    /// creatures and/or planeswalkers your opponents control, where X is
    /// the number of lands you control."
    DamageDividedByLands {
        targets: Vec<TargetSpec>,
    },
    VeilOfSummer {
        colors: Vec<Color>,
    },
    /// CR 701.62a: manifest dread.
    ManifestDread,
    /// CR 701.40b, 708.8: turn the face-down source face up.
    TurnFaceUp,
    /// Internal: the counter a card found by a search enters with, put on
    /// it once an entry choice is answered.
    CounterOnEntered {
        object_id: ObjectId,
        counter: CounterType,
    },
    /// Internal: the answer to a decision of one of these effects.
    Answered {
        step: AllosaurusStep,
        chosen: Vec<SpellTarget>,
    },
}

/// The decision an Allosaurus Combo effect waits on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AllosaurusStep {
    CreaturesFromHand,
    SacrificeForPower,
    GenesisLand {
        looked: Vec<ObjectId>,
    },
    GenesisCard {
        looked: Vec<ObjectId>,
    },
    /// CR 701.62a: the other card goes to the graveyard.
    Manifest {
        looked: Vec<ObjectId>,
    },
}

impl AllosaurusEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::SearchBySacrificedManaValue { .. } => "SearchBySacrificedManaValue",
            Self::ExileSourceSpell => "ExileSourceSpell",
            Self::PutCreaturesFromHand => "PutCreaturesFromHand",
            Self::MaySacrificeAnotherForPower => "MaySacrificeAnotherForPower",
            Self::HasteAndPumpByPower { .. } => "HasteAndPumpByPower",
            Self::LandOrCardFromTop { .. } => "LandOrCardFromTop",
            Self::DamageDividedByLands { .. } => "DamageDividedByLands",
            Self::VeilOfSummer { .. } => "VeilOfSummer",
            Self::ManifestDread => "ManifestDread",
            Self::TurnFaceUp => "TurnFaceUp",
            Self::CounterOnEntered { .. } => "CounterOnEntered",
            Self::Answered { .. } => "AllosaurusAnswered",
        }
    }

    /// The targets the effect names, for the target visitors.
    pub fn target_slots(&self) -> Vec<&TargetSpec> {
        match self {
            Self::HasteAndPumpByPower { target } => vec![target],
            Self::DamageDividedByLands { targets } => targets.iter().collect(),
            _ => vec![],
        }
    }

    pub fn target_slots_mut(&mut self) -> Vec<&mut TargetSpec> {
        match self {
            Self::HasteAndPumpByPower { target } => vec![target],
            Self::DamageDividedByLands { targets } => targets.iter_mut().collect(),
            _ => vec![],
        }
    }
}

impl From<AllosaurusEffect> for Effect {
    fn from(effect: AllosaurusEffect) -> Self {
        ExtendedEffect::Allosaurus(effect).into()
    }
}

/// CR 701.40a, 701.40b: a 2/2 creature with no name, no text and no mana
/// cost. A creature card can be turned face up for its mana cost as a
/// special action.
pub fn face_down_definition(card: &CardDefinition) -> CardDefinition {
    let turn_face_up = card
        .card_types
        .contains(&CardType::Creature)
        .then_some(card.mana_cost.clone())
        .flatten()
        .map(|cost| {
            ActivatedAbility::on_stack(
                vec![AbilityCost::Mana(cost)],
                AllosaurusEffect::TurnFaceUp.into(),
            )
            .without_stack()
        });
    CardDefinition {
        name: FACE_DOWN_NAME.into(),
        card_types: vec![CardType::Creature],
        power: Some(FACE_DOWN_SIZE),
        toughness: Some(FACE_DOWN_SIZE),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Battlefield, turn_face_up.into_iter().collect())]),
            ..Default::default()
        },
        ..Default::default()
    }
}
