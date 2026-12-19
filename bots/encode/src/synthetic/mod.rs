//! Synthetic observations for the encoder tests, until the environment's
//! fuzz corpus exists. Each sample is a hidden game state shaped like a Ruby
//! Storm or Esper Goryo's game, the view one seat has of it, and a decision
//! point over that view. The same seed always gives the same sample.

mod cards;
mod points;
mod redact;
mod table;

use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::view::{DecisionPoint, PublicView};
use mtg_bots_contract::vocab::{DecisionKind, Seat};
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

pub use cards::{CardBook, CardKind, CardTraits, SyntheticDeck};
pub use points::sample_kind;
pub use table::{EngineId, SeatCell, Table, TableObject, TableZone};

/// Keeps the point builder's random stream apart from the table's, so a
/// change in how a point is built does not change the table of a seed.
const POINT_STREAM: u64 = 0x9e37_79b9_7f4a_7c15;
/// Keeps the seat-cell and kind draw apart from the table's stream.
const KIND_STREAM: u64 = 0x1656_67b1_9e37_79f9;
/// Keeps the hidden permutation's random stream apart from the others.
const PERMUTE_STREAM: u64 = 0xc2b2_ae3d_27d4_eb4f;

#[derive(Debug, Clone)]
pub struct Sample {
    pub seed: u64,
    pub cell: SeatCell,
    pub seat: Seat,
    pub deck: DeckId,
    pub table: Table,
    pub view: PublicView,
    pub point: DecisionPoint,
}

#[derive(Debug, Clone)]
pub struct Generator {
    book: CardBook,
}

impl Default for Generator {
    fn default() -> Self {
        Self::new()
    }
}

impl Generator {
    pub fn new() -> Self {
        Self {
            book: CardBook::embedded(),
        }
    }

    pub fn book(&self) -> &CardBook {
        &self.book
    }

    /// A sample whose seat-cell and decision kind are drawn from `seed`.
    pub fn sample(&self, seed: u64) -> Sample {
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ KIND_STREAM);
        let cell = *SeatCell::ALL.choose(&mut rng).expect("non-empty");
        let kind = sample_kind(&mut rng);
        self.sample_with(seed, cell, kind)
    }

    /// A sample for a chosen seat-cell and decision kind.
    pub fn sample_with(&self, seed: u64, cell: SeatCell, kind: DecisionKind) -> Sample {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let table = Table::deal(&self.book, cell, kind, &mut rng);
        let seat = table.priority;
        let mut view = self.observe(&table, seat);
        let mut point_rng = ChaCha8Rng::seed_from_u64(seed ^ POINT_STREAM);
        let point = points::decision_point(&mut view, kind, &self.book, &mut point_rng);
        Sample {
            seed,
            cell,
            seat,
            deck: self.book.deck(cell.deck(seat)).id,
            table,
            view,
            point,
        }
    }

    /// The view `seat` has of `table`, with no prefix.
    pub fn observe(&self, table: &Table, seat: Seat) -> PublicView {
        redact::observe(table, seat, &self.book)
    }

    /// The sample's view after everything the acting seat cannot see is
    /// reordered: library order, the opponent's hand against the
    /// opponent's library, and the object storage order. The prefix is
    /// public, so it carries over.
    pub fn permuted_view(&self, sample: &Sample) -> PublicView {
        let mut table = sample.table.clone();
        let mut rng = ChaCha8Rng::seed_from_u64(sample.seed ^ PERMUTE_STREAM);
        table.permute_hidden(sample.seat, &mut rng);
        let mut view = self.observe(&table, sample.seat);
        view.prefix = sample.view.prefix.clone();
        view
    }
}
