//! Why the environment stopped a game. A fault is never resampled: the actor
//! aborts the game and counts it.

use mtg_bots_contract::vocab::{DecisionKind, Seat};

/// Where the fault happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultContext {
    /// The seat that was deciding.
    pub seat: Seat,
    /// The card the decision is about, when there is one.
    pub card: Option<String>,
    pub decision: DecisionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EnvFault {
    /// The engine refused an action the oracle listed.
    #[error("the engine refused a listed action ({context:?}): {message}")]
    Refusal {
        context: FaultContext,
        message: String,
    },
    /// The oracle could not decide a candidate within its node budget.
    #[error("the oracle ran out of its node budget ({context:?})")]
    OracleBudget { context: FaultContext },
    /// The oracle has no model for a cost, a choice or a source.
    #[error("the oracle cannot model this decision ({context:?}): {reason}")]
    OracleUnsupported {
        context: FaultContext,
        reason: String,
    },
    /// The decision point does not encode, for example a view with more
    /// referenced objects than `MAX_TOKENS` holds. The game is given up and
    /// the episodes of both seats are dropped. Evaluation records an overflow
    /// as a draw with `oracle_faults` set, which the Elo ladder leaves out
    /// and the paired statistics count as a draw.
    #[error("the decision does not encode ({context:?}): {reason}")]
    Encode {
        context: FaultContext,
        reason: String,
        /// The point is valid and too large, rather than a bug.
        overflow: bool,
    },
    /// A seat's list cannot start a game: it is not a legal Modern deck, it
    /// is wider than the observation reads, or it names a card the card
    /// table has no row for.
    #[error("the list for {seat:?} cannot start a game: {reason}")]
    IllegalList { seat: Seat, reason: String },
    /// The game waits on a player and nothing is legal, or the setup failed.
    #[error("the game cannot go on ({context:?}): {reason}")]
    DeadEnd {
        context: FaultContext,
        reason: String,
    },
}

impl EnvFault {
    /// Where a fault during a game happened. A list that cannot start a
    /// game has no decision.
    pub fn context(&self) -> Option<&FaultContext> {
        match self {
            Self::Refusal { context, .. }
            | Self::OracleBudget { context }
            | Self::OracleUnsupported { context, .. }
            | Self::Encode { context, .. }
            | Self::DeadEnd { context, .. } => Some(context),
            Self::IllegalList { .. } => None,
        }
    }
}
