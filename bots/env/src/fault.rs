//! Why the environment stopped a game. A fault is never resampled: the actor
//! aborts the game and counts it.

use mtg_bots_contract::vocab::DecisionKind;
use mtg_engine::soak::Deck;

/// Where the fault happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultContext {
    /// The deck of the seat that was deciding.
    pub deck: Deck,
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
    /// The game waits on a player and nothing is legal, or the setup failed.
    #[error("the game cannot go on ({context:?}): {reason}")]
    DeadEnd {
        context: FaultContext,
        reason: String,
    },
}

impl EnvFault {
    pub fn context(&self) -> &FaultContext {
        match self {
            Self::Refusal { context, .. }
            | Self::OracleBudget { context }
            | Self::OracleUnsupported { context, .. }
            | Self::DeadEnd { context, .. } => context,
        }
    }
}
