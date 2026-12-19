//! `mtg-bot bench-infer`: the Step 2 inference benchmark. It runs a
//! checkpoint's network on batches built from the checkpoint's parity rows,
//! back to back for a fixed time per batch size, and reports decisions per
//! second with the p50 and p99 latency of one network run.

use std::time::{Duration, Instant};

use hdrhistogram::Histogram;
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::tensors::ObsRow;
use serde::Serialize;
use thiserror::Error;

use crate::infer::model::{Model, ModelError};

const MICROS_PER_MILLI: f64 = 1_000.0;
const P50: f64 = 50.0;
const P99: f64 = 99.0;
const HISTOGRAM_DIGITS: u8 = 3;
/// The slowest run the latency histogram holds, one minute. A slower run is recorded as one
/// minute.
const MAX_RUN_MICROS: u64 = 60_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct InferBenchOptions {
    pub batches: Vec<usize>,
    pub per_batch: Duration,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InferBenchRow {
    pub batch: usize,
    /// The padded token and candidate counts of the batch, which set the
    /// cost of one run.
    pub tokens: usize,
    pub candidates: usize,
    pub runs: u64,
    pub decisions_per_second: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InferBenchReport {
    pub device: String,
    pub checkpoint: String,
    pub rows: Vec<InferBenchRow>,
}

#[derive(Debug, Error)]
pub enum InferBenchError {
    #[error("the checkpoint has no parity rows to build batches from")]
    NoRows,
    #[error("a batch size must be at least 1")]
    EmptyBatch,
    #[error(transparent)]
    Model(#[from] ModelError),
}

/// `batch` rows taken from `rows` in order, wrapping around.
pub fn tile(rows: &[ObsRow], batch: usize) -> Vec<ObsRow> {
    rows.iter().cycle().take(batch).cloned().collect()
}

fn latency_ms(histogram: &Histogram<u64>, quantile: f64) -> f64 {
    histogram.value_at_percentile(quantile) as f64 / MICROS_PER_MILLI
}

/// Runs `model` on each batch size for `per_batch`, with at least one run
/// per size.
pub fn bench_model(
    model: &mut dyn Model,
    rows: &[ObsRow],
    options: &InferBenchOptions,
) -> Result<Vec<InferBenchRow>, InferBenchError> {
    if rows.is_empty() {
        return Err(InferBenchError::NoRows);
    }
    let mut report = Vec::with_capacity(options.batches.len());
    for &batch in &options.batches {
        if batch == 0 {
            return Err(InferBenchError::EmptyBatch);
        }
        let inputs = collate(&tile(rows, batch));
        let mut latency = Histogram::<u64>::new_with_bounds(1, MAX_RUN_MICROS, HISTOGRAM_DIGITS)
            .expect("the latency bounds and precision are valid");
        let started = Instant::now();
        let mut runs = 0u64;
        while runs == 0 || started.elapsed() < options.per_batch {
            let run_started = Instant::now();
            model.run(&inputs)?.check(&inputs)?;
            latency.saturating_record(run_started.elapsed().as_micros() as u64);
            runs += 1;
        }
        let seconds = started.elapsed().as_secs_f64();
        report.push(InferBenchRow {
            batch,
            tokens: inputs.tokens,
            candidates: inputs.candidates,
            runs,
            decisions_per_second: (runs * batch as u64) as f64 / seconds,
            p50_ms: latency_ms(&latency, P50),
            p99_ms: latency_ms(&latency, P99),
        });
    }
    Ok(report)
}
