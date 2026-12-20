//! What one seat can see, and the decision it faces. These are plain data with
//! no engine types: the environment builds them and the encoder reads them.

use crate::ids::CardId;
use crate::lists::{OwnList, RevealedCards};
use crate::parts::PartId;
use crate::vocab::{CandKind, Color, DecisionKind, Phase, Seat, StackKind, Zone};

/// A public object's id for one observing seat. `HandleAllocator` hands
/// them out, one allocator per seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(pub u32);

/// A position in `DecisionPoint::candidates`, after `canonicalize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CandidateIndex(pub u16);

/// What a candidate, a prefix pick or an object points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ref {
    Object(Handle),
    Player(Seat),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ManaPool {
    pub white: u16,
    pub blue: u16,
    pub black: u16,
    pub red: u16,
    pub green: u16,
    pub colorless: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerView {
    pub life: i32,
    pub mana_pool: ManaPool,
    pub hand_size: u16,
    pub library_size: u16,
    pub spells_cast_this_turn: u16,
    pub lands_played_this_turn: u16,
    pub poison: u16,
    pub energy: u16,
    pub mulligans: u16,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    pub plus_one: u16,
    pub minus_one: u16,
    pub loyalty: u16,
    /// Every other kind of counter, such as charge, lore or time, summed.
    pub other: u16,
}

impl Counters {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combat {
    Attacking(Ref),
    Blocking { attacker: Handle },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creature {
    pub power: i32,
    pub toughness: i32,
    pub damage: u32,
}

/// Where an object is, with the facts that only apply in that zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Battlefield {
        tapped: bool,
        summoning_sick: bool,
        face_down: bool,
        /// `Some` exactly when the permanent is a creature now.
        creature: Option<Creature>,
        attached_to: Option<Handle>,
        combat: Option<Combat>,
    },
    Stack {
        kind: StackKind,
        /// 0 is the top of the stack.
        position: u16,
        first_target: Option<Ref>,
    },
    Hand,
    /// A library card the observing seat can name. `position` is set only
    /// when the seat knows where the card is, such as after a scry. A card
    /// the seat sees during a search has no position.
    Library {
        position: Option<u16>,
    },
    Graveyard,
    Exile {
        face_down: bool,
    },
    Command,
}

impl Place {
    pub fn zone(&self) -> Zone {
        match self {
            Self::Battlefield { .. } => Zone::Battlefield,
            Self::Stack { .. } => Zone::Stack,
            Self::Hand => Zone::Hand,
            Self::Library { .. } => Zone::Library,
            Self::Graveyard => Zone::Graveyard,
            Self::Exile { .. } => Zone::Exile,
            Self::Command => Zone::Command,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectView {
    pub handle: Handle,
    /// `CardId::UNKNOWN` when the observing seat cannot name the card. A
    /// token uses its `token:<name>` row.
    pub card: CardId,
    pub controller: Seat,
    pub owner: Seat,
    pub is_token: bool,
    pub is_land: bool,
    /// The back face of a double-faced card is up (CR 712.2), as for a
    /// flipped Ajani or a modal double-faced card played as its land face.
    /// `card` is then the front face's row, the only row the card has.
    pub transformed: bool,
    pub counters: Counters,
    /// The color chosen as the object entered, such as for Sunken Citadel.
    pub chosen_color: Option<Color>,
    /// The object is part of an effect that names it later, such as a card
    /// exiled "until" something happens.
    pub has_linked_effect: bool,
    pub place: Place,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PublicView {
    pub seat: Seat,
    pub turn: u16,
    pub turns_remaining: u16,
    pub phase: Phase,
    pub active_player: Seat,
    pub priority: Seat,
    /// Indexed by `Seat::index`.
    pub players: [PlayerView; 2],
    /// Every object the seat can see: the battlefield, the stack, both
    /// graveyards, exile, the command zone, the seat's hand and the library
    /// cards it can name. The encoder groups graveyard and exile cards, so
    /// the environment lists each one here. The order does not matter.
    pub objects: Vec<ObjectView>,
    /// The observing seat's decklist, main deck and sideboard, with the
    /// copies of each entry it cannot point at yet.
    pub own_list: OwnList,
    /// The opponent's cards the seat has seen, never the opponent's list.
    pub opponent_revealed: RevealedCards,
    /// The earlier picks of the action being built, in pick order.
    pub prefix: Vec<Candidate>,
}

impl PublicView {
    pub fn player(&self, seat: Seat) -> &PlayerView {
        &self.players[seat.index()]
    }
}

/// The numbers a candidate commits to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CandidateValues {
    /// A mode number, an X or other chosen number, a division amount, an
    /// order position or a color code.
    pub index: u32,
    pub mana_value: u32,
    pub life_paid: u32,
    /// For `activate_ability`: the ability's position among the activated
    /// abilities printed on the source, from 0.
    pub ability: Option<u16>,
    /// The `card_parts.csv` row of the mode or activated ability the
    /// candidate picks, or `PartId::NONE`.
    pub part: PartId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub kind: CandKind,
    /// The row a `name_card` or `creature_type` candidate names.
    pub card: Option<CardId>,
    pub refs: [Option<Ref>; 2],
    pub values: CandidateValues,
}

/// One sub-point of the decision tree with its exact legal candidates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionPoint {
    pub kind: DecisionKind,
    pub candidates: Vec<Candidate>,
}
