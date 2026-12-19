//! `mtg-bot golden`: the parity golden set. It samples observation rows
//! from the environment's uniform-random fuzz games over the four
//! Experiment 1 seat-cells, keeps at least `MIN_PER_KIND` rows of every
//! decision kind the games reach, and writes them as one stamped
//! observation stream. The learner adds its PyTorch outputs to make a
//! parity file (`bots/bot/scripts/make_parity_fixture.py` shows how).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use arrow_ipc::writer::{IpcWriteOptions, StreamWriter};
use arrow_ipc::CompressionType;
use arrow_schema::Schema;
use mtg_bots_contract::batch::observations_to_batch;
use mtg_bots_contract::metadata::stamp_metadata;
use mtg_bots_contract::schema::observation_schema;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::vocab::{DecisionKind, Vocabulary};
use mtg_bots_contract::ContractError;
use mtg_encode::{EncodedDecision, ReferenceEncoder};
use mtg_env::fuzz::play_random;
use mtg_env::{Env, EnvConfig};
use serde::Serialize;
use thiserror::Error;

use crate::decks::{deck_id, experiment_cells, UnknownDeck};

/// The spec's golden set size.
pub const GOLDEN_ROWS: usize = 4096;
/// Rows of each decision kind kept before the rest are filled in game
/// order, so rare kinds such as `choose_color` are in the set. A set too
/// small for that many of every kind keeps an equal share of each.
pub const MIN_PER_KIND: usize = 16;
/// Every this many decisions of a game becomes a candidate row, so the
/// set spans whole games rather than their openings.
pub const STRIDE: u32 = 5;
/// The candidate pool is this many times the set, so the rare kinds have
/// rows to take from.
const POOL_FACTOR: usize = 4;

#[derive(Debug, Error)]
pub enum GoldenError {
    #[error(transparent)]
    Contract(#[from] ContractError),
    #[error(transparent)]
    Deck(#[from] UnknownDeck),
    #[error("cannot write {path}: {message}")]
    Write { path: String, message: String },
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct GoldenSummary {
    pub rows: usize,
    pub games: u64,
    /// Rows per decision kind name.
    pub kinds: BTreeMap<String, usize>,
}

fn kind_name(kind: DecisionKind) -> String {
    DecisionKind::NAMES
        .get(usize::from(kind.code()))
        .map_or_else(|| format!("{kind:?}"), |name| (*name).to_owned())
}

/// The pool of candidate rows in game order, with their decision kinds.
fn pool(rows: usize, first_seed: u64) -> Result<(Vec<(DecisionKind, ObsRow)>, u64), GoldenError> {
    let target = rows * POOL_FACTOR;
    let cells = experiment_cells();
    let config = EnvConfig::default();
    let mut pool = vec![];
    let mut games = 0;
    let mut seed = first_seed;
    while pool.len() < target {
        for cell in &cells {
            let deck = |env: &Env, seat| deck_id(env.deck(seat));
            let mut failure: Option<GoldenError> = None;
            // A game that faults still gave valid rows before the fault.
            let _played = play_random(*cell, seed, &config, |env| {
                if failure.is_some() || env.game_step() % STRIDE != 0 || pool.len() >= target {
                    return;
                }
                let Some(seat) = env.to_act() else {
                    return;
                };
                let deck = match deck(env, seat) {
                    Ok(deck) => deck,
                    Err(error) => {
                        failure = Some(error.into());
                        return;
                    }
                };
                let mut point = env.legal(seat).clone();
                if let Ok(decision) = EncodedDecision::new(
                    &ReferenceEncoder,
                    &env.observe(seat),
                    &mut point,
                    deck,
                    env.game_step(),
                ) {
                    pool.push((decision.kind(), decision.into_row()));
                }
            });
            if let Some(error) = failure {
                return Err(error);
            }
            games += 1;
        }
        seed += 1;
    }
    Ok((pool, games))
}

/// Picks `rows` rows: up to `MIN_PER_KIND` of each kind first, in pool
/// order, then the earliest rows not yet taken.
pub fn golden_rows(
    rows: usize,
    first_seed: u64,
) -> Result<(Vec<ObsRow>, GoldenSummary), GoldenError> {
    let (pool, games) = pool(rows, first_seed)?;
    let mut taken = vec![false; pool.len()];
    let distinct: BTreeSet<DecisionKind> = pool.iter().map(|(kind, _)| *kind).collect();
    let quota = MIN_PER_KIND.min(rows / distinct.len().max(1));
    let mut per_kind: BTreeMap<DecisionKind, usize> = BTreeMap::new();
    for (position, (kind, _)) in pool.iter().enumerate() {
        let count = per_kind.entry(*kind).or_default();
        if *count < quota {
            *count += 1;
            taken[position] = true;
        }
    }
    let mut left = rows.saturating_sub(taken.iter().filter(|taken| **taken).count());
    for flag in taken.iter_mut() {
        if left == 0 {
            break;
        }
        if !*flag {
            *flag = true;
            left -= 1;
        }
    }
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let chosen: Vec<ObsRow> = pool
        .into_iter()
        .zip(taken)
        .filter(|(_, taken)| *taken)
        .take(rows)
        .map(|((kind, row), _)| {
            *kinds.entry(kind_name(kind)).or_default() += 1;
            row
        })
        .collect();
    let summary = GoldenSummary {
        rows: chosen.len(),
        games,
        kinds,
    };
    Ok((chosen, summary))
}

/// The rows as one stamped observation stream with zstd buffer
/// compression. Most token slots are zero: 256 rows take 5.1 MB without
/// compression and about 50 KB with it.
pub fn golden_bytes(rows: &[ObsRow]) -> Result<Vec<u8>, ContractError> {
    let schema = Arc::new(Schema::new_with_metadata(
        observation_schema().fields().clone(),
        stamp_metadata(&Stamp::local()),
    ));
    let batch = observations_to_batch(rows)?.with_schema(schema.clone())?;
    let options = IpcWriteOptions::default().try_with_compression(Some(CompressionType::ZSTD))?;
    let mut writer = StreamWriter::try_new_with_options(Vec::new(), &schema, options)?;
    writer.write(&batch)?;
    writer.finish()?;
    Ok(writer.into_inner()?)
}

/// Writes the rows with `golden_bytes`.
pub fn write_golden(path: &Path, rows: &[ObsRow]) -> Result<(), GoldenError> {
    let failed = |message: String| GoldenError::Write {
        path: path.display().to_string(),
        message,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| failed(error.to_string()))?;
    }
    fs::write(path, golden_bytes(rows)?).map_err(|error| failed(error.to_string()))
}
