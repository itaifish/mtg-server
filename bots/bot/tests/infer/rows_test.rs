//! A batch that does not fit one model run runs in groups, and every row
//! gets the output it would get in a single run.

use std::num::NonZeroUsize;

use mtg_bot::infer::config::BatchLimits;
use mtg_bot::infer::model::{Model, ModelError, ModelOutput};
use mtg_bot::infer::rows::run_rows;
use mtg_bots_contract::collate::Collated;

use crate::support::{fake_outputs, row};

const VERSION: u64 = 3;
const ROWS: u64 = 12;
const CANDIDATES: usize = 4;
const TOKEN_STRIDE: usize = 5;
const MAX_ROW_WIDTH: usize = 30;
const ROW_TOKENS: usize = 64;

/// Records the padded row-tokens of every run.
#[derive(Default)]
struct Recording {
    runs: Vec<usize>,
}

impl Model for Recording {
    fn run(&mut self, inputs: &Collated) -> Result<ModelOutput, ModelError> {
        self.runs.push(inputs.batch * inputs.tokens);
        Ok(fake_outputs(inputs, VERSION))
    }
}

fn limits(max_row_tokens: usize) -> BatchLimits {
    BatchLimits {
        max_row_tokens: NonZeroUsize::new(max_row_tokens).expect("not zero"),
        ..BatchLimits::default()
    }
}

#[test]
fn grouped_runs_return_the_outputs_of_one_run_in_row_order() {
    let rows: Vec<_> = (0..ROWS)
        .map(|seed| {
            let index = seed as usize;
            row(
                seed,
                1 + index * TOKEN_STRIDE % MAX_ROW_WIDTH,
                1 + index % CANDIDATES,
            )
        })
        .collect();
    let mut single = Recording::default();
    let expected = run_rows(&mut single, &rows, BatchLimits::default()).expect("the run succeeds");
    let mut grouped = Recording::default();
    let actual = run_rows(&mut grouped, &rows, limits(ROW_TOKENS)).expect("the run succeeds");
    assert_eq!(single.runs.len(), 1);
    assert!(grouped.runs.len() > 1);
    assert!(grouped
        .runs
        .iter()
        .all(|&row_tokens| row_tokens <= ROW_TOKENS));
    assert_eq!(actual, expected);
    for (output, row) in actual.iter().zip(&rows) {
        assert_eq!(output.logits.len(), row.candidates().len());
    }
}
