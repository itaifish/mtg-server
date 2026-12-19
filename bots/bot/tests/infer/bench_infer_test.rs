//! `bench-infer`: batch tiling, the report rows, and a run of the parity
//! fixture checkpoint on the CPU.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use mtg_bot::bench_infer::{bench_model, tile, InferBenchError, InferBenchOptions};
use mtg_bot::infer::config::Device;
use mtg_bot::infer::loader::files;
use mtg_bot::infer::model::{Model, ModelError, ModelOutput};
use mtg_bot::infer::ort_model::OrtModel;
use mtg_bot::infer::parity::read;
use mtg_bots_contract::collate::Collated;

use crate::support::{environment, fake_outputs, row};

const FIXTURE: &str = "fixtures/parity/fixture-u00000001";
const TOKENS: usize = 5;
const CANDIDATES: usize = 3;
const BATCHES: [usize; 2] = [1, 7];
const SHORT: Duration = Duration::from_millis(20);

const RUN_TIME: Duration = Duration::from_millis(3);

#[derive(Default)]
struct CountingModel {
    batches: Vec<usize>,
    delay: Duration,
}

impl Model for CountingModel {
    fn run(&mut self, inputs: &Collated) -> Result<ModelOutput, ModelError> {
        self.batches.push(inputs.batch);
        sleep(self.delay);
        Ok(fake_outputs(inputs, 0))
    }
}

fn options(per_batch: Duration) -> InferBenchOptions {
    InferBenchOptions {
        batches: BATCHES.to_vec(),
        per_batch,
    }
}

#[test]
fn tile_repeats_the_rows_in_order() {
    let rows = vec![row(1, TOKENS, CANDIDATES), row(2, TOKENS, CANDIDATES)];
    let tiled = tile(&rows, 5);
    assert_eq!(tiled.len(), 5);
    assert_eq!(tiled[0], rows[0]);
    assert_eq!(tiled[1], rows[1]);
    assert_eq!(tiled[4], rows[0]);
}

#[test]
fn every_batch_size_gets_a_row_with_full_batches() {
    let rows = vec![row(1, TOKENS, CANDIDATES), row(2, TOKENS, CANDIDATES)];
    let mut model = CountingModel::default();
    let report = bench_model(&mut model, &rows, &options(SHORT)).expect("the bench runs");
    assert_eq!(
        report.iter().map(|row| row.batch).collect::<Vec<_>>(),
        BATCHES
    );
    for entry in &report {
        assert!(entry.runs >= 1);
        assert_eq!(entry.tokens, TOKENS);
        assert_eq!(entry.candidates, CANDIDATES);
        assert!(entry.decisions_per_second > 0.0);
        assert!(entry.p50_ms <= entry.p99_ms);
    }
    let total: u64 = report.iter().map(|row| row.runs).sum();
    assert_eq!(model.batches.len() as u64, total);
    assert!(model.batches.iter().all(|batch| BATCHES.contains(batch)));
}

#[test]
fn latency_is_reported_in_milliseconds() {
    let rows = vec![row(1, TOKENS, CANDIDATES)];
    let mut model = CountingModel {
        delay: RUN_TIME,
        ..CountingModel::default()
    };
    let report = bench_model(&mut model, &rows, &options(SHORT)).expect("the bench runs");
    let floor = RUN_TIME.as_secs_f64() * 1_000.0;
    for entry in &report {
        assert!(
            entry.p50_ms >= floor,
            "p50 {} ms under {floor} ms",
            entry.p50_ms
        );
        assert!(entry.p99_ms >= entry.p50_ms);
    }
}

#[test]
fn a_zero_duration_still_runs_each_batch_once() {
    let rows = vec![row(1, TOKENS, CANDIDATES)];
    let mut model = CountingModel::default();
    let report = bench_model(&mut model, &rows, &options(Duration::ZERO)).expect("the bench runs");
    assert!(report.iter().all(|row| row.runs == 1));
}

#[test]
fn no_rows_and_an_empty_batch_are_errors() {
    let mut model = CountingModel::default();
    assert!(matches!(
        bench_model(&mut model, &[], &options(SHORT)),
        Err(InferBenchError::NoRows)
    ));
    let empty = InferBenchOptions {
        batches: vec![0],
        per_batch: SHORT,
    };
    assert!(matches!(
        bench_model(&mut model, &[row(1, TOKENS, CANDIDATES)], &empty),
        Err(InferBenchError::EmptyBatch)
    ));
}

#[test]
fn the_fixture_checkpoint_runs_on_the_cpu() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let (mut model, _) = OrtModel::load(&environment(), &dir.join(files::MODEL), Device::Cpu)
        .expect("the fixture model loads");
    let parity = read(&dir.join(files::PARITY)).expect("the fixture parity file reads");
    let report = bench_model(&mut model, &parity.rows, &options(SHORT)).expect("the bench runs");
    assert_eq!(report.len(), BATCHES.len());
    assert!(report.iter().all(|row| row.decisions_per_second > 0.0));
}
