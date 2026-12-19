use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::ramp::RampEffect;
use super::Effect;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{PlayerSpec, TargetSpec};

const NONE_ADDED: u32 = 0;

/// Effects of the storm decks: cards exiled to play later, flashback given
/// to a graveyard, a card from outside the game, and a coin flip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComboEffect {
    /// "Exile the top N cards of your library. Until the end of your next
    /// turn, you may play those cards."
    ImpulseDraw { count: u32 },
    /// "Exile all the cards from your hand, then draw that many cards.
    /// Until the end of your next turn, you may play cards exiled this
    /// way."
    ExileHandThenDraw,
    /// CR 702.34a: "Each [type] card in your graveyard gains flashback
    /// until end of turn. The flashback cost is equal to its mana cost."
    GrantFlashback { card_types: Vec<CardType> },
    /// CR 400.11b: "You may play a card from outside the game this turn."
    /// The controller chooses the card as the effect resolves.
    PlayFromOutsideTheGame,
    /// Internal: the card chosen for `PlayFromOutsideTheGame`.
    BringFromOutside { object_id: ObjectId },
    /// "Put any number of cards from your hand on the bottom of your
    /// library, then draw that many cards plus `extra`."
    BottomAnyNumberThenDraw { extra: u32 },
    /// Internal: draws for the cards that left the hand since it held
    /// `hand_before` cards.
    DrawForBottomed { hand_before: u32, extra: u32 },
    /// CR 705.1, 705.2: the controller flips a coin, and wins or loses the
    /// flip. Neither branch names a target.
    FlipCoin { won: Box<Effect>, lost: Box<Effect> },
    /// "Exile the top N cards of your library. You may cast [type] spells
    /// from among them this turn without paying their mana costs."
    ExileTopMayCastFree {
        count: u32,
        card_types: Vec<CardType>,
    },
    /// "Until your next turn, [type] spells you cast cost {N} less to
    /// cast."
    SpellsCostLessUntilNextTurn {
        card_types: Vec<CardType>,
        amount: u32,
    },
    /// CR 716.2a: the source Class gains its next level.
    GainClassLevel,
    /// "Add one mana of any color" `remaining` times, after `added` mana
    /// of the same effect.
    AddManaAnyColor {
        remaining: u32,
        player: PlayerSpec,
        #[serde(default, skip_serializing_if = "is_zero")]
        added: u32,
    },
    /// "This deals `amount` damage divided as you choose among one or two
    /// targets." The targets are chosen as the effect resolves. A game
    /// saved with this effect on the stack still resolves it.
    DividedDamage { amount: u32, max_targets: u32 },
    /// CR 601.2c, 601.2d: "deals `amount` damage divided as you choose
    /// among one or two targets". The targets are `targets`, chosen as the
    /// spell or ability goes on the stack, and at least `fewest` of them.
    /// Each declared target gets an equal share and the first ones get the
    /// remainder. A target that is illegal on resolution gets no damage
    /// (CR 608.2b), and its share is not given to the others.
    DividedDamageAmong {
        amount: u32,
        fewest: usize,
        targets: Vec<TargetSpec>,
    },
}

impl ComboEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ImpulseDraw { .. } => "ImpulseDraw",
            Self::ExileHandThenDraw => "ExileHandThenDraw",
            Self::GrantFlashback { .. } => "GrantFlashback",
            Self::PlayFromOutsideTheGame => "PlayFromOutsideTheGame",
            Self::BringFromOutside { .. } => "BringFromOutside",
            Self::BottomAnyNumberThenDraw { .. } => "BottomAnyNumberThenDraw",
            Self::DrawForBottomed { .. } => "DrawForBottomed",
            Self::FlipCoin { .. } => "FlipCoin",
            Self::ExileTopMayCastFree { .. } => "ExileTopMayCastFree",
            Self::SpellsCostLessUntilNextTurn { .. } => "SpellsCostLessUntilNextTurn",
            Self::GainClassLevel => "GainClassLevel",
            Self::AddManaAnyColor { .. } => "AddManaAnyColor",
            Self::DividedDamage { .. } => "DividedDamage",
            Self::DividedDamageAmong { .. } => "DividedDamageAmong",
        }
    }
}

/// CR 601.2c: the fewest targets `effect` can be put on the stack with,
/// when it takes a variable number of them. `None` when every target it
/// names must be chosen.
pub fn fewest_targets(effect: &Effect) -> Option<usize> {
    match effect {
        Effect::Sequence(effects) => effects.iter().find_map(fewest_targets),
        Effect::Extended(extended) => match extended.as_ref() {
            ExtendedEffect::Combo(ComboEffect::DividedDamageAmong { fewest, .. }) => Some(*fewest),
            ExtendedEffect::Ramp(RampEffect::UpToTargets { fewest, .. }) => Some(*fewest),
            _ => None,
        },
        _ => None,
    }
}

impl ComboEffect {
    /// "Add `count` mana of any color", one mana at a time.
    pub fn mana_of_any_color(count: u32, player: PlayerSpec) -> Self {
        Self::AddManaAnyColor {
            remaining: count,
            player,
            added: NONE_ADDED,
        }
    }
}

impl From<ComboEffect> for Effect {
    fn from(effect: ComboEffect) -> Self {
        ExtendedEffect::Combo(effect).into()
    }
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}
