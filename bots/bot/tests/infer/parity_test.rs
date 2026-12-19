use mtg_bot::infer::loader::files;
use mtg_bot::infer::parity::{self, column};
use mtg_bots_contract::spec::spec;

use crate::support::{row, write_parity, CheckpointDir};

const ROWS: u64 = 3;
const TOKENS: usize = 2;
const CANDIDATES: usize = 4;
const LOGIT_STEP: f32 = 0.5;
const VALUE: f32 = -0.25;

#[test]
fn the_parity_columns_are_the_ones_schema_json_adds() {
    let extra: Vec<&str> = spec()
        .parity
        .extra_columns
        .iter()
        .map(|extra| extra.name.as_str())
        .collect();
    assert_eq!(extra, [column::LOGITS, column::EXPECTED_VALUE]);
}

#[test]
fn a_written_parity_file_reads_back() {
    let rows: Vec<_> = (0..ROWS)
        .map(|seed| row(seed, TOKENS, CANDIDATES))
        .collect();
    let set = parity::ParitySet {
        logits: rows
            .iter()
            .map(|row| {
                (0..row.candidates().len())
                    .map(|c| c as f32 * LOGIT_STEP)
                    .collect()
            })
            .collect(),
        values: vec![VALUE; rows.len()],
        rows,
    };
    let dir = CheckpointDir::new();
    let path = dir.path().join(files::PARITY);
    write_parity(&path, &set);
    assert_eq!(parity::read(&path).expect("the parity file reads"), set);
}
