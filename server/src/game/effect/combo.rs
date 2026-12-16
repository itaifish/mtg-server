use serde::{Deserialize, Serialize};

use super::extended::ExtendedEffect;
use super::Effect;
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::PlayerSpec;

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
    /// "Add one mana of any color" `remaining` times.
    AddManaAnyColor { remaining: u32, player: PlayerSpec },
    /// "This deals `amount` damage divided as you choose among one or two
    /// targets." The targets are chosen as the effect resolves.
    DividedDamage { amount: u32, max_targets: u32 },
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
        }
    }
}

impl From<ComboEffect> for Effect {
    fn from(effect: ComboEffect) -> Self {
        ExtendedEffect::Combo(effect).into()
    }
}
