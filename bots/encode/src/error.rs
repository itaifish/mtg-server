use mtg_bots_contract::{ContractError, MAX_CANDIDATES, MAX_TOKENS};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EncodeError {
    /// `encoder.md` forbids dropping a token to fit. The actor aborts the
    /// game, logs the view and counts it in `EncoderOverflows`.
    #[error("the view needs {tokens} tokens, more than MAX_TOKENS ({MAX_TOKENS})")]
    TokenOverflow { tokens: usize },
    #[error("the point has {candidates} candidates, more than MAX_CANDIDATES ({MAX_CANDIDATES})")]
    CandidateOverflow { candidates: usize },
    #[error("the decision point has no candidates")]
    NoCandidates,
    #[error("the decision has game_step {game_step}, which is not after the previous decision's {previous}")]
    GameStepOrder { previous: u32, game_step: u32 },
    #[error("the writer records deck {episode}, but the decision was encoded for deck {row}")]
    DeckMismatch { episode: u16, row: u16 },
    #[error(transparent)]
    Contract(ContractError),
}

impl EncodeError {
    /// True when the view or point is valid but too large to encode. Any
    /// other error is a bug in the environment or the encoder.
    pub fn is_overflow(&self) -> bool {
        matches!(
            self,
            Self::TokenOverflow { .. } | Self::CandidateOverflow { .. }
        )
    }
}

impl From<ContractError> for EncodeError {
    fn from(error: ContractError) -> Self {
        match error {
            ContractError::TokenCount { tokens } if tokens > MAX_TOKENS => {
                Self::TokenOverflow { tokens }
            }
            ContractError::CandidateCount { candidates } if candidates > MAX_CANDIDATES => {
                Self::CandidateOverflow { candidates }
            }
            ContractError::CandidateCount { .. } => Self::NoCandidates,
            other => Self::Contract(other),
        }
    }
}
