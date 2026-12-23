//! How a GPU memory budget splits into session arenas and model run sizes.

use std::num::NonZeroUsize;

use mtg_bots_contract::constants::MAX_TOKENS;

use crate::infer::config::defaults::RESIDENT_SESSIONS;
use crate::infer::memory::{
    MemoryError, SessionMemory, ARENA_HEADROOM, MIB, ROW_TOKEN_BYTES, TRANSIENT_SESSIONS,
};

const RESIDENT: usize = 4;
const BUDGET_MIB: usize = 9216;
const ARENA_MIB: usize = 1536;
const ROW_TOKENS: usize = 12_288;

fn resident(sessions: usize) -> NonZeroUsize {
    NonZeroUsize::new(sessions).expect("a test holds sessions")
}

#[test]
fn the_budget_splits_across_resident_and_transient_sessions() {
    let memory = SessionMemory::split(BUDGET_MIB, resident(RESIDENT)).expect("the budget fits");
    assert_eq!(memory.arena_bytes.get(), ARENA_MIB * MIB);
    assert_eq!(memory.max_row_tokens.get(), ROW_TOKENS);
}

#[test]
fn every_arena_together_stays_inside_the_budget() {
    let memory = SessionMemory::split(BUDGET_MIB, resident(RESIDENT)).expect("the budget fits");
    let sessions = RESIDENT + TRANSIENT_SESSIONS;
    assert!(memory.arena_bytes.get() * sessions <= BUDGET_MIB * MIB);
    assert!(
        memory.max_row_tokens.get() * ROW_TOKEN_BYTES * ARENA_HEADROOM <= memory.arena_bytes.get()
    );
}

#[test]
fn more_resident_sessions_get_smaller_arenas() {
    let few = SessionMemory::split(BUDGET_MIB, resident(1)).expect("the budget fits");
    let many = SessionMemory::split(BUDGET_MIB, resident(RESIDENT)).expect("the budget fits");
    assert!(many.arena_bytes < few.arena_bytes);
    assert!(many.max_row_tokens < few.max_row_tokens);
}

#[test]
fn a_budget_without_room_for_one_full_row_is_rejected() {
    let sessions = RESIDENT + TRANSIENT_SESSIONS;
    let one_row_mib = MAX_TOKENS * ROW_TOKEN_BYTES * ARENA_HEADROOM * sessions / MIB;
    let error = SessionMemory::split(one_row_mib - 1, resident(RESIDENT))
        .expect_err("the budget is too small");
    assert!(matches!(error, MemoryError::TooSmall { .. }), "{error}");
    assert!(SessionMemory::split(one_row_mib, resident(RESIDENT)).is_ok());
}

#[test]
fn the_default_resident_sessions_fit_the_inference_budget_with_room_for_a_full_row() {
    let memory =
        SessionMemory::split(BUDGET_MIB, resident(RESIDENT_SESSIONS)).expect("the budget fits");
    assert!(memory.max_row_tokens.get() >= MAX_TOKENS);
    assert!(
        memory.arena_bytes.get() * (RESIDENT_SESSIONS + TRANSIENT_SESSIONS) <= BUDGET_MIB * MIB
    );
}
