//! The token budget: `encoder.md` caps a row at `MAX_TOKENS` tokens, and the
//! encoder fails rather than drop one. Every state of the fuzz corpus must
//! fit. Until the environment's corpus exists, the synthetic corpus stands
//! in for it with the same size and the same four seat-cells.

use std::collections::BTreeSet;

use mtg_bots_contract::vocab::{Seat, TokenType};
use mtg_bots_contract::{MAX_CANDIDATES, MAX_TOKENS};
use mtg_encode::synthetic::{sample_kind, SeatCell};
use mtg_encode::{Histogram, TokenCensus};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::support::{encode_sample, generator};

const CORPUS_STATES: u64 = 10_000;
const KIND_SEED: u64 = 0x5eed;
const MEDIAN: f64 = 0.5;
const TAIL: f64 = 0.99;

#[test]
fn every_synthetic_corpus_state_fits_the_token_budget() {
    let cells = u64::try_from(SeatCell::ALL.len()).expect("small");
    let per_cell = CORPUS_STATES / cells;
    let mut kinds = ChaCha8Rng::seed_from_u64(KIND_SEED);
    let mut tokens = Histogram::default();
    let mut candidates = Histogram::default();
    let mut objects = Histogram::default();
    let mut seats = BTreeSet::new();
    let mut largest = (0, 0);
    for (cell_index, cell) in (0..cells).zip(SeatCell::ALL) {
        for offset in 0..per_cell {
            let seed = cell_index * per_cell + offset;
            let sample = generator().sample_with(seed, cell, sample_kind(&mut kinds));
            let row = encode_sample(&sample);
            let census = TokenCensus::of(&row);
            tokens.record(census.total());
            objects.record(census.count(TokenType::Object));
            candidates.record(row.candidates().len());
            seats.insert((cell_index, sample.seat == Seat::Play));
            if census.total() > largest.1 {
                largest = (seed, census.total());
            }
        }
    }
    eprintln!(
        "tokens: mean {:.1}, p50 {:?}, p99 {:?}, max {:?} (seed {}); objects max {:?}; candidates p99 {:?}, max {:?}",
        tokens.mean().unwrap_or_default(),
        tokens.quantile(MEDIAN),
        tokens.quantile(TAIL),
        tokens.max(),
        largest.0,
        objects.max(),
        candidates.quantile(TAIL),
        candidates.max(),
    );
    assert_eq!(tokens.samples(), CORPUS_STATES);
    assert_eq!(
        seats.len(),
        SeatCell::ALL.len() * 2,
        "both seats of every seat-cell act"
    );
    assert!(tokens.max().is_some_and(|max| max <= MAX_TOKENS));
    assert!(candidates.max().is_some_and(|max| max <= MAX_CANDIDATES));
}
