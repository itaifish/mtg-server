//! The parity gate a checkpoint passes before it serves: the network's
//! outputs on the checkpoint's parity rows, compared with the PyTorch outputs
//! the learner stored, by `mtg_bots_contract::parity::compare_row`.

use std::fmt;
use std::fs::File;
use std::path::Path;

use arrow_array::cast::AsArray;
use arrow_array::types::Float32Type;
use arrow_array::{Array, RecordBatch};
use arrow_ipc::reader::StreamReader;
use mtg_bots_contract::batch::batch_to_observations;
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::parity::{compare_row, Tolerance};
use mtg_bots_contract::tensors::ObsRow;

use crate::infer::error::LoadError;
use crate::infer::model::Model;

/// The columns `schema.json` adds to the observation columns in a parity
/// file, under `parity.extra_columns`.
pub mod column {
    pub const LOGITS: &str = "logits";
    pub const EXPECTED_VALUE: &str = "expected_value";
}

/// Rows with the PyTorch logits of their real candidates and the value.
#[derive(Debug, Clone, PartialEq)]
pub struct ParitySet {
    pub rows: Vec<ObsRow>,
    pub logits: Vec<Vec<f32>>,
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParityReport {
    pub rows: usize,
    pub failures: usize,
    pub max_abs_diff: f64,
    pub max_kl: f64,
}

impl ParityReport {
    pub fn passed(&self) -> bool {
        self.failures == 0
    }
}

impl fmt::Display for ParityReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} of {} rows outside the tolerance, largest absolute difference {:e}, largest KL {:e}",
            self.failures, self.rows, self.max_abs_diff, self.max_kl
        )
    }
}

fn invalid(path: &Path) -> impl Fn(String) -> LoadError + '_ {
    move |message| LoadError::ParityFile {
        path: path.to_owned(),
        message,
    }
}

fn read_batch(batch: &RecordBatch, path: &Path) -> Result<ParitySet, LoadError> {
    let column = |name: &str| {
        batch
            .column_by_name(name)
            .ok_or_else(|| invalid(path)(format!("no {name} column")))
    };
    let logits = column(column::LOGITS)?
        .as_list_opt::<i32>()
        .ok_or_else(|| invalid(path)(format!("{} is not a list", column::LOGITS)))?;
    let values = column(column::EXPECTED_VALUE)?
        .as_primitive_opt::<Float32Type>()
        .ok_or_else(|| invalid(path)(format!("{} is not float32", column::EXPECTED_VALUE)))?;
    let logits = (0..logits.len())
        .map(|row| {
            logits
                .value(row)
                .as_primitive_opt::<Float32Type>()
                .map(|values| values.values().to_vec())
                .ok_or_else(|| invalid(path)(format!("{} items are not float32", column::LOGITS)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ParitySet {
        rows: batch_to_observations(batch)?,
        logits,
        values: values.values().to_vec(),
    })
}

/// Reads an Arrow IPC stream with the parity schema. The stream may hold
/// several record batches.
pub fn read(path: &Path) -> Result<ParitySet, LoadError> {
    let file = File::open(path).map_err(|source| LoadError::Io {
        path: path.to_owned(),
        source,
    })?;
    let reader =
        StreamReader::try_new(file, None).map_err(|error| invalid(path)(error.to_string()))?;
    let mut set = ParitySet {
        rows: Vec::new(),
        logits: Vec::new(),
        values: Vec::new(),
    };
    for batch in reader {
        let part = read_batch(
            &batch.map_err(|error| invalid(path)(error.to_string()))?,
            path,
        )?;
        set.rows.extend(part.rows);
        set.logits.extend(part.logits);
        set.values.extend(part.values);
    }
    match set
        .rows
        .iter()
        .zip(&set.logits)
        .position(|(row, logits)| row.candidates().len() != logits.len())
    {
        Some(row) => Err(invalid(path)(format!(
            "row {row} has {} logits for {} candidates",
            set.logits[row].len(),
            set.rows[row].candidates().len()
        ))),
        None => Ok(set),
    }
}

/// Runs the network on the parity rows in chunks of `chunk` rows and
/// compares every row with the contract's fp32 tolerances.
pub fn check(
    model: &mut dyn Model,
    set: &ParitySet,
    chunk: usize,
) -> Result<ParityReport, LoadError> {
    let tolerance = Tolerance::from_spec();
    let mut report = ParityReport {
        rows: set.rows.len(),
        failures: 0,
        max_abs_diff: 0.0,
        max_kl: 0.0,
    };
    for (start, rows) in (0..).step_by(chunk).zip(set.rows.chunks(chunk)) {
        let inputs = collate(rows);
        let output = model.run(&inputs)?;
        output.check(&inputs)?;
        for (b, row) in rows.iter().enumerate() {
            let offset = b * inputs.candidates;
            let actual = &output.logits[offset..offset + row.candidates().len()];
            let parity = compare_row(
                &set.logits[start + b],
                actual,
                set.values[start + b],
                output.values[b],
                &tolerance,
            )?;
            report.max_abs_diff = report.max_abs_diff.max(parity.max_abs_diff);
            report.max_kl = report.max_kl.max(parity.kl);
            if !tolerance.passes(&parity) {
                report.failures += 1;
            }
        }
    }
    Ok(report)
}
