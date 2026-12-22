//! How the service splits its GPU memory budget across sessions.
//!
//! Every ONNX Runtime session on the CUDA device has a separate memory
//! arena. An arena keeps the memory it has grown to until its session is
//! dropped, so the arenas of every session the service may hold at once must
//! fit in the budget together.

use std::num::NonZeroUsize;

use mtg_bots_contract::constants::MAX_TOKENS;
use thiserror::Error;

pub const MIB: usize = 1024 * 1024;

/// The peak memory ONNX Runtime 1.32 needs for one padded row-token of the
/// Experiment 1 network, rounded up. On the CPU provider with the arena off,
/// it needs 35 KiB at 97 tokens a row and 62 KiB at 512 tokens a row.
/// Attention holds several batch x heads x tokens x tokens tensors, so the
/// cost grows with the padded width.
pub const ROW_TOKEN_BYTES: usize = 64 * 1024;

/// Each arena is this many times the peak of one model run. Batches of
/// different shapes leave free blocks the arena cannot join, and the CUDA
/// kernels do not use exactly the memory the CPU measurement saw.
pub const ARENA_HEADROOM: usize = 2;

/// Sessions held beyond the resident cap. One is a checkpoint that loads
/// and runs its parity rows. The other is an evicted session that is still
/// finishing a batch.
pub const TRANSIENT_SESSIONS: usize = 2;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MemoryError {
    #[error(
        "a GPU memory budget of {budget_mib} MiB gives each of {sessions} sessions room for \
         {row_tokens} padded row-tokens, fewer than one row of {MAX_TOKENS} tokens"
    )]
    TooSmall {
        budget_mib: usize,
        sessions: usize,
        row_tokens: usize,
    },
}

/// The arena limit of every session and the padded row-tokens one model run
/// may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionMemory {
    pub arena_bytes: NonZeroUsize,
    pub max_row_tokens: NonZeroUsize,
}

impl SessionMemory {
    pub fn split(budget_mib: usize, resident: NonZeroUsize) -> Result<Self, MemoryError> {
        let sessions = resident.get() + TRANSIENT_SESSIONS;
        let arena_bytes = budget_mib * MIB / sessions;
        let row_tokens = arena_bytes / (ROW_TOKEN_BYTES * ARENA_HEADROOM);
        match (
            row_tokens >= MAX_TOKENS,
            NonZeroUsize::new(arena_bytes),
            NonZeroUsize::new(row_tokens),
        ) {
            (true, Some(arena_bytes), Some(max_row_tokens)) => Ok(Self {
                arena_bytes,
                max_row_tokens,
            }),
            _ => Err(MemoryError::TooSmall {
                budget_mib,
                sessions,
                row_tokens,
            }),
        }
    }
}
