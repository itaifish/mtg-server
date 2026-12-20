use mtg_bots_contract::{ContractError, MAX_CANDIDATES, MAX_TOKENS};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EncodeError {
    /// The tokens the overflow policy in `encoder.md` never drops (the
    /// global, player, deck and prefix tokens and every referenced object)
    /// do not fit. The game is given up, the episodes of both seats are
    /// dropped, and the actor counts it in `EncoderOverflows`.
    #[error("the view needs {tokens} tokens it cannot drop, more than MAX_TOKENS ({MAX_TOKENS})")]
    TokenOverflow { tokens: usize },
    #[error("the point has {candidates} candidates, more than MAX_CANDIDATES ({MAX_CANDIDATES})")]
    CandidateOverflow { candidates: usize },
    #[error("the decision point has no candidates")]
    NoCandidates,
    #[error("the decision has game_step {game_step}, which is not after the previous decision's {previous}")]
    GameStepOrder { previous: u32, game_step: u32 },
    #[error(transparent)]
    Contract(ContractError),
}

impl EncodeError {
    /// True when the view or point is valid but too large to encode. Any
    /// other error is a bug in the environment or the encoder.
    pub fn is_overflow(&self) -> bool {
        match self {
            Self::TokenOverflow { .. } | Self::CandidateOverflow { .. } => true,
            Self::Contract(error) => error.is_overflow(),
            Self::NoCandidates | Self::GameStepOrder { .. } => false,
        }
    }
}

impl From<ContractError> for EncodeError {
    fn from(error: ContractError) -> Self {
        match error {
            ContractError::TokenCount { tokens } if tokens > MAX_TOKENS => {
                Self::TokenOverflow { tokens }
            }
            ContractError::StateTokenCount { tokens, .. } => Self::TokenOverflow { tokens },
            ContractError::CandidateCount { candidates } if candidates > MAX_CANDIDATES => {
                Self::CandidateOverflow { candidates }
            }
            ContractError::CandidateCount { .. } => Self::NoCandidates,
            other => Self::Contract(other),
        }
    }
}
