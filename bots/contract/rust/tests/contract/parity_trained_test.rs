//! The parity gate on a row of a trained checkpoint, whose logits reach 40.

use std::fs;

use mtg_bots_contract::parity::{compare_row, RowParity, Tolerance};
use serde::Deserialize;

use crate::fixtures::fixtures_dir;

const FIXTURE: &str = "parity_trained_row.json";

#[derive(Deserialize)]
struct TrainedRow {
    expected_logits: Vec<f32>,
    expected_value: f32,
    onnxruntime_cpu_logits: Vec<f32>,
    onnxruntime_cpu_value: f32,
    tf32_logits: Vec<f32>,
    tf32_value: f32,
}

fn trained_row() -> TrainedRow {
    let text = fs::read_to_string(fixtures_dir().join(FIXTURE)).expect("the fixture reads");
    serde_json::from_str(&text).expect("the fixture parses")
}

fn compare(row: &TrainedRow, logits: &[f32], value: f32) -> RowParity {
    compare_row(
        &row.expected_logits,
        logits,
        row.expected_value,
        value,
        &Tolerance::from_spec(),
    )
    .expect("same length")
}

#[test]
fn onnx_runtime_on_the_cpu_passes_a_trained_row() {
    let row = trained_row();
    let parity = compare(&row, &row.onnxruntime_cpu_logits, row.onnxruntime_cpu_value);
    assert!(Tolerance::from_spec().passes(&parity), "{parity:?}");
}

#[test]
fn tf32_matmuls_fail_a_trained_row_with_the_top_action_unchanged() {
    let row = trained_row();
    let parity = compare(&row, &row.tf32_logits, row.tf32_value);
    let tolerance = Tolerance::from_spec();
    assert!(!tolerance.passes(&parity), "{parity:?}");
    assert!(parity.kl <= tolerance.max_kl, "{parity:?}");
    assert!(parity.top_agrees, "{parity:?}");
}
