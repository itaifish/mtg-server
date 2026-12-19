//! Where a network decision comes from. An actor collects the pending
//! decisions of its games, groups them by the checkpoint each game pinned,
//! and asks a `Policy` once per group. The scripted bots in `soak` and
//! `random` play whole seats instead and never go through this trait.

pub mod ort_local;
pub mod random;
pub mod remote;
pub mod soak;

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::CandidateIndex;
use thiserror::Error;

pub use crate::infer::scoring::Selection;

/// The network's choice for one row: a candidate index in the row's
/// canonical order, its log-probability and the value estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Act {
    pub action: CandidateIndex,
    pub logp: f32,
    pub value: f32,
}

/// One row's result. A row the service could not score fails alone, and
/// the actor aborts that game and counts a refusal.
pub type RowOutcome = Result<Act, String>;

#[derive(Debug, Error)]
pub enum PolicyError {
    #[error("the inference service failed: {0}")]
    Remote(String),
    #[error("cannot load checkpoint {checkpoint}: {message}")]
    Load {
        checkpoint: CheckpointId,
        message: String,
    },
    #[error("the network failed: {0}")]
    Model(String),
    #[error("the policy returned {found} results for {expected} rows")]
    RowCount { expected: usize, found: usize },
    #[error("this process plays no network seat, but a game asked for checkpoint {0}")]
    NoNetwork(CheckpointId),
}

pub trait Policy {
    /// The choice for every row, in row order, from `checkpoint`.
    fn act(
        &mut self,
        checkpoint: &CheckpointId,
        rows: &[ObsRow],
        selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError>;
}

impl<T: Policy + ?Sized> Policy for Box<T> {
    fn act(
        &mut self,
        checkpoint: &CheckpointId,
        rows: &[ObsRow],
        selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError> {
        (**self).act(checkpoint, rows, selection)
    }
}

/// The policy of a process whose seats are all scripted bots.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNetwork;

impl Policy for NoNetwork {
    fn act(
        &mut self,
        checkpoint: &CheckpointId,
        _rows: &[ObsRow],
        _selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError> {
        Err(PolicyError::NoNetwork(checkpoint.clone()))
    }
}

/// Checks that a policy answered every row.
pub fn check_count(rows: usize, outcomes: Vec<RowOutcome>) -> Result<Vec<RowOutcome>, PolicyError> {
    if outcomes.len() == rows {
        Ok(outcomes)
    } else {
        Err(PolicyError::RowCount {
            expected: rows,
            found: outcomes.len(),
        })
    }
}
