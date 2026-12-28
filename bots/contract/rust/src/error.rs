#[cfg(feature = "arrow")]
use arrow_schema::ArrowError;
use thiserror::Error;

use crate::constants::{MAX_CANDIDATES, MAX_TOKENS};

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
    #[error("{file} has {rows} rows, more than its capacity of {capacity}")]
    TableFull {
        file: &'static str,
        rows: usize,
        capacity: usize,
    },
    #[error("the stamp names {rows} rows of {file}, but this build has {local}; rebuild with the newer contract")]
    NewerTable {
        file: &'static str,
        rows: usize,
        local: usize,
    },
    #[error("card_features.csv was computed for features_version {table}, and this build is features_version {contract}")]
    FeatureTableVersion { table: u32, contract: u32 },
    #[error("the stamp's {file} is not a prefix of this build's table; rows were renumbered")]
    TableMismatch { file: &'static str },
    #[error("the checkpoint knows {checkpoint} rows of card_ids.csv and the request only {request}; the client must be rebuilt with the newer contract")]
    RequestTableOlder { checkpoint: usize, request: usize },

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
    #[error("an observation needs 1 to MAX_CANDIDATES candidates, not {candidates}")]
    CandidateCount { candidates: usize },
    #[error("candidate {position} is not after candidate {} in the canonical order; run encode::canonicalize", position - 1)]
    NotCanonical { position: usize },
    #[error(
        "candidates {first} and {second} encode the same, so the policy cannot tell them apart"
    )]
    DuplicateCandidate { first: usize, second: usize },
    #[error("two objects in the view have handle {handle}")]
    DuplicateHandle { handle: u32 },
    #[error("a reference names handle {handle}, which has no object token")]
    UnknownHandle { handle: u32 },
    #[error("a candidate points at token {index} of {tokens}")]
    DanglingRef { index: u16, tokens: usize },

    #[error("{id:?} is not <run-id>-u<8-digit update>")]
    BadCheckpointId { id: String },
    #[error(
        "reward {reward}, terminal {terminal} and turn_cap {turn_cap} are not a valid episode end"
    )]
    BadEnd {
        reward: f32,
        terminal: bool,
        turn_cap: bool,
    },
    #[error("reward {reward} is outside [-1, 1]")]
    RewardRange { reward: f32 },
    #[error("{opponent:?} is not checkpoint:<checkpoint-id> or bot:<name>@<version>")]
    BadOpponent { opponent: String },
    #[error("row {row} has a game_step that is not after the previous row's")]
    GameStepOrder { row: usize },
    #[error("a trajectory decision needs at least two candidates")]
    ForcedDecision,
    #[error("action {action} is not one of {candidates} candidates")]
    ActionOutOfRange { action: u16, candidates: usize },
    #[error("an episode needs at least one decision")]
    EmptyEpisode,
    #[error("{hash:?} is not a hex SHA-256")]
    BadListHash { hash: String },

    #[error("the {section} entry for card {card} has {count} copies; an entry needs at least one copy of a card the seat can name")]
    BadListEntry {
        section: &'static str,
        card: u32,
        count: u16,
    },
    #[error("two copies of a list have the same key")]
    DuplicateListCopy,
    #[error("the list has {entries} distinct entries, main deck and sideboard counted apart, and the observation has room for {max}")]
    ListTooWide { entries: usize, max: usize },
    #[error("the global token, the player tokens, the referenced objects and the prefix need {tokens} tokens, and the observation has room for {max}; no other token can be dropped")]
    StateTokenCount { tokens: usize, max: usize },

    #[error("the batch has no column {0:?}")]
    MissingColumn(&'static str),
    #[error("column {0:?} has the wrong type")]
    ColumnType(&'static str),
    #[error("column {column:?} row {row} breaks the trajectory contract")]
    InconsistentColumn { column: &'static str, row: usize },
    #[error("the metadata has no {0:?}")]
    MissingMetadata(&'static str),
    #[error("the metadata {key:?} is {value:?}, which does not parse")]
    BadMetadata { key: &'static str, value: String },
    #[error("the metadata {key:?} is {found:?}, expected {expected:?}")]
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

    #[error("the batch does not have the trajectory schema")]
    SchemaMismatch,
    #[error("the observation stream has no record batch")]
    NoBatch,
    #[error("the observation stream has more than one record batch")]
    ExtraBatch,
    #[error("not an IPC schema message: {0}")]
    BadSchemaMessage(String),

    #[cfg(feature = "arrow")]
    #[error(transparent)]
    Arrow(#[from] ArrowError),
}

impl ContractError {
    /// True when a valid view or point is too large to encode: more tokens
    /// than the overflow policy can make room for, or more candidates than
    /// `MAX_CANDIDATES`.
    pub fn is_overflow(&self) -> bool {
        match self {
            Self::StateTokenCount { .. } => true,
            Self::TokenCount { tokens } => *tokens > MAX_TOKENS,
            Self::CandidateCount { candidates } => *candidates > MAX_CANDIDATES,
            _ => false,
        }
    }
}
