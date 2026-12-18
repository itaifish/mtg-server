#[cfg(feature = "arrow")]
use arrow_schema::ArrowError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ContractError {
    #[error("{vocabulary} has no code {code}")]
    UnknownCode { vocabulary: &'static str, code: i64 },
    #[error("{vocabulary} has no value named {name:?}")]
    UnknownName {
        vocabulary: &'static str,
        name: String,
    },

    #[error("the lock file has no valid {0:?} line")]
    LockField(&'static str),
    #[error("{file} is not valid CSV: {message}")]
    Csv { file: &'static str, message: String },
    #[error("{file} row {position} has id {id}; ids must equal their row number")]
    IdOutOfOrder {
        file: &'static str,
        id: u32,
        position: usize,
    },
    #[error("{file} does not match its lock file; rows are append-only, so run bots/contract/scripts/update_ids.py")]
    LockMismatch { file: &'static str },
    #[error("{file} row {id} must be {name:?}")]
    ReservedRow {
        file: &'static str,
        id: u32,
        name: &'static str,
    },
    #[error("deck_ids.csv has {decks} decks, more than the posterior has slots for")]
    TooManyDecks { decks: usize },

    #[error("{values} values but {mask} mask entries")]
    MaskLength { values: usize, mask: usize },
    #[error("no candidate is legal")]
    NoLegalCandidate,
    #[error("{candidates} candidates do not fit a u16 index")]
    TooManyCandidates { candidates: usize },
    #[error("the uniform draw {uniform} is outside [0, 1)")]
    UniformOutOfRange { uniform: f64 },

    #[error("{code} is neither a token index nor NO_REF")]
    BadTokenRef { code: i32 },
    #[error("an observation needs 1 to MAX_TOKENS tokens, not {tokens}")]
    TokenCount { tokens: usize },
    #[error("token 0 must be the global token")]
    GlobalTokenFirst,
    #[error("an observation needs at least one candidate")]
    NoCandidates,
    #[error("a candidate points at token {index} of {tokens}")]
    DanglingRef { index: u16, tokens: usize },

    #[error("{id:?} is not <run-id>-u<8-digit update>")]
    BadCheckpointId { id: String },
    #[error("reward {reward}, terminal {terminal} and truncated {truncated} are not a valid episode end")]
    BadEnd {
        reward: f32,
        terminal: bool,
        truncated: bool,
    },
    #[error("a trajectory decision needs at least two candidates")]
    ForcedDecision,
    #[error("action {action} is not one of {candidates} candidates")]
    ActionOutOfRange { action: u16, candidates: usize },
    #[error("an episode needs at least one decision")]
    EmptyEpisode,
    #[error("the episode plays deck {episode} but a row plays deck {row}")]
    DeckMismatch { episode: u16, row: u16 },

    #[error("the batch has no column {0:?}")]
    MissingColumn(&'static str),
    #[error("column {0:?} has the wrong type")]
    ColumnType(&'static str),
    #[error("column {column:?} row {row} breaks the trajectory contract")]
    InconsistentColumn { column: &'static str, row: usize },
    #[error("shard metadata has no {0:?}")]
    MissingMetadata(&'static str),
    #[error("shard metadata {key:?} is {found:?}, expected {expected:?}")]
    VersionMismatch {
        key: &'static str,
        expected: String,
        found: String,
    },
    #[error("a {mode} shard cannot hold this episode")]
    ModeMismatch { mode: &'static str },
    #[error("a fixed-size list in {column:?} has width {found}, expected {expected}")]
    Width {
        column: &'static str,
        expected: usize,
        found: usize,
    },

    #[error("not an IPC schema message: {0}")]
    BadSchemaMessage(String),

    #[cfg(feature = "arrow")]
    #[error(transparent)]
    Arrow(#[from] ArrowError),
}
