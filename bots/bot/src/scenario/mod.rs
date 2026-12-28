//! Scripted starting positions. A scenario game starts a normal game, plays
//! the scripted steps, and hands both seats to the usual policies at a
//! takeover point. `bots/bot/scenarios/README.md` describes the file format
//! and the rules that match a step to a candidate.
//!
//! There are two kinds:
//! 1. A line scenario fixes the deal and scripts every decision of both
//!    seats up to a win of the Storm seat.
//! 2. A recipe scenario fixes only the kind of card in each slot of the
//!    Storm seat's opening hand and scripts the opening. The rest of the
//!    deal is shuffled from the game seed, so no two games are the same.

pub mod deal;
pub mod describe;
pub mod draw;
pub mod recipe;
pub mod replay;
#[cfg(feature = "scenarios")]
pub mod set;
pub mod text;

use mtg_bots_contract::vocab::{CandKind, Seat, Vocabulary};
use mtg_engine::soak::Matchup;

/// CR 103.5: each player draws a hand of seven cards.
pub const OPENING_HAND: usize = 7;
/// What separates the words of a step's action and of a file's keys.
pub(crate) const WORD_SEPARATOR: &str = " ";

/// How the cards of a scenario game are dealt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deal {
    /// The environment deals from this seed, as `Env::new` does.
    Seed(u64),
    Recipe(RecipeDeal),
}

/// A deal that fixes only the kind of card in each slot. The rest of a
/// seat's deck is shuffled from the game seed. A seat with no slot is dealt
/// as in any game.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeDeal {
    /// Indexed by `Seat::index`.
    pub seats: [SeatSlots; 2],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeatSlots {
    /// The seat's opening hand holds one card for each of these, then the
    /// top cards of the rest of its deck up to `OPENING_HAND`.
    pub hand: Vec<Slot>,
    /// The top cards of the seat's library, the first one drawn first.
    pub library_top: Vec<Slot>,
}

impl SeatSlots {
    pub fn is_empty(&self) -> bool {
        self.hand.is_empty() && self.library_top.is_empty()
    }
}

/// One card of a recipe hand: any one of `cards`. A step names the card
/// the game drew as `{name}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub name: String,
    pub cards: Vec<String>,
}

/// One scripted decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub seat: Seat,
    /// The game turn of the decision.
    pub turn: u32,
    /// The description of the candidate to take, as `describe` writes it.
    pub action: String,
    /// Which of the candidates with that description to take, from 1.
    pub pick: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Line,
    Recipe,
}

impl Kind {
    pub const ALL: [Self; 2] = [Self::Line, Self::Recipe];

    pub fn index(self) -> usize {
        match self {
            Self::Line => 0,
            Self::Recipe => 1,
        }
    }

    pub fn name(self) -> &'static str {
        const NAMES: [&str; Kind::ALL.len()] = ["line", "recipe"];
        NAMES[self.index()]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenario {
    /// The file name without its extension, or the recipe's name.
    pub name: String,
    /// The opening the other seat of a recipe plays.
    pub opponent_opening: Option<String>,
    /// The first deck is on the play.
    pub matchup: Matchup,
    /// The seat whose line the steps script.
    pub storm_seat: Seat,
    pub deal: Deal,
    pub steps: Vec<Step>,
    /// The takeover points the file marks, each as the steps played before
    /// it. A file that marks none uses the last turn, see `takeovers`.
    pub marked_takeovers: Vec<usize>,
    /// What each seat does at a decision the next step does not take, in
    /// order of preference, indexed by `Seat::index`. A seat with no entry
    /// has every decision scripted.
    pub fill: [Vec<String>; 2],
}

impl Scenario {
    pub fn kind(&self) -> Kind {
        match self.deal {
            Deal::Seed(_) => Kind::Line,
            Deal::Recipe(_) => Kind::Recipe,
        }
    }

    /// The seed of the game's random stream, for a deal that fixes it.
    pub fn fixed_seed(&self) -> Option<u64> {
        match &self.deal {
            Deal::Seed(seed) => Some(*seed),
            Deal::Recipe(_) => None,
        }
    }

    pub fn recipe_deal(&self) -> Option<&RecipeDeal> {
        match &self.deal {
            Deal::Recipe(slots) => Some(slots),
            Deal::Seed(_) => None,
        }
    }

    /// The game turn of the last step. A line scenario wins on it.
    pub fn last_turn(&self) -> Option<u32> {
        self.steps.last().map(|step| step.turn)
    }

    /// The position of the step that casts the finisher: the first step of
    /// the last turn that casts the card of the last spell the Storm seat
    /// casts. `None` when the Storm seat casts no spell on the last turn.
    pub fn finisher_cast(&self) -> Option<usize> {
        let last_turn = self.last_turn();
        let casts = |step: &&Step| {
            step.seat == self.storm_seat
                && Some(step.turn) == last_turn
                && step
                    .action
                    .split(WORD_SEPARATOR)
                    .next()
                    .is_some_and(|kind| kind == CandKind::CastSpell.name())
        };
        let finisher = &self.steps.iter().rfind(casts)?.action;
        self.steps
            .iter()
            .position(|step| casts(&step) && step.action == *finisher)
    }

    /// How many steps a game may play before the policies take over. A file
    /// that marks no takeover point allows every point of the last turn,
    /// from its start through the point just before the finisher is cast.
    /// Most steps after that cast choose the target of a storm copy. A game
    /// that started among them would decide nothing else. With no finisher
    /// the last point is the one before the last step.
    pub fn takeovers(&self) -> Vec<usize> {
        if !self.marked_takeovers.is_empty() {
            return self.marked_takeovers.clone();
        }
        let last_turn = self.last_turn();
        let before = self
            .steps
            .iter()
            .position(|step| Some(step.turn) == last_turn)
            .unwrap_or(0);
        let last = self
            .finisher_cast()
            .unwrap_or_else(|| self.steps.len().saturating_sub(1));
        (before..=last).collect()
    }
}
