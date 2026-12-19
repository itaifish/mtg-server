//! `mtg-bot parity --checkpoint <dir>`: the Rust side of the parity gate
//! the learner runs before it publishes a checkpoint. It loads
//! `policy.onnx` on the CPU and, when the host has one, on a CUDA device,
//! runs the PyTorch reference rows of every parity file through each, and
//! compares them with `Tolerance::from_spec()`.
//!
//! The parity files are Arrow streams with the parity schema of
//! `schema.json` (observation columns, `logits`, `expected_value`):
//! 1. `<dir>/parity.arrow`, the learner's sample rows. Required.
//! 2. `<dir>/golden.arrow`, the golden set with this checkpoint's PyTorch
//!    outputs, when the learner wrote one, or the file `--golden` names.

use std::path::{Path, PathBuf};

use mtg_bots_contract::ids::Tables;
use ort::environment::Environment;
use serde::Serialize;
use thiserror::Error;

use crate::infer::config::Device;
use crate::infer::error::LoadError;
use crate::infer::loader::files;
use crate::infer::ort_model::OrtModel;
use crate::infer::parity::{check, read, ParitySet};

pub const GOLDEN: &str = "golden.arrow";
/// Rows per network run, the service's largest batch.
pub const CHUNK_ROWS: usize = 1024;
const CPU_NAME: &str = "cpu";
const CUDA_NAME: &str = "cuda";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRequest {
    Cpu,
    /// A CUDA device that must load.
    Cuda {
        device_id: i32,
    },
    /// A CUDA device, skipped with a note when the host has none.
    CudaIfAvailable {
        device_id: i32,
    },
}

impl DeviceRequest {
    fn device(self) -> Device {
        match self {
            Self::Cpu => Device::Cpu,
            Self::Cuda { device_id } | Self::CudaIfAvailable { device_id } => {
                Device::Cuda { device_id }
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Cpu => CPU_NAME,
            Self::Cuda { .. } | Self::CudaIfAvailable { .. } => CUDA_NAME,
        }
    }
}

#[derive(Debug, Error)]
pub enum ParityError {
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error("{0} has no parity.arrow")]
    NoParityFile(PathBuf),
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FileResult {
    pub file: String,
    pub device: &'static str,
    pub rows: usize,
    pub failures: usize,
    pub max_abs_diff: f64,
    pub max_kl: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ParitySummary {
    pub checkpoint: String,
    pub results: Vec<FileResult>,
    /// Devices that were asked for if available and could not load.
    pub skipped: Vec<String>,
    pub passed: bool,
}

fn parity_files(
    dir: &Path,
    golden: Option<&Path>,
) -> Result<Vec<(String, ParitySet)>, ParityError> {
    let sample = dir.join(files::PARITY);
    if !sample.is_file() {
        return Err(ParityError::NoParityFile(dir.to_owned()));
    }
    let mut sets = vec![(files::PARITY.to_owned(), read(&sample)?)];
    let golden = golden.map_or_else(|| dir.join(GOLDEN), Path::to_owned);
    if golden.is_file() {
        sets.push((golden.display().to_string(), read(&golden)?));
    }
    Ok(sets)
}

/// Checks the checkpoint in `dir` on every requested device.
pub fn check_checkpoint(
    environment: &Environment,
    dir: &Path,
    golden: Option<&Path>,
    devices: &[DeviceRequest],
) -> Result<ParitySummary, ParityError> {
    let sets = parity_files(dir, golden)?;
    let mut results = vec![];
    let mut skipped = vec![];
    for request in devices {
        let loaded = OrtModel::load(environment, &dir.join(files::MODEL), request.device());
        let (mut model, stamp) = match (loaded, request) {
            (Ok(loaded), _) => loaded,
            (Err(error), DeviceRequest::CudaIfAvailable { .. }) => {
                skipped.push(format!("{}: {error}", request.name()));
                continue;
            }
            (Err(error), _) => return Err(error.into()),
        };
        stamp.check(Tables::embedded()).map_err(LoadError::from)?;
        for (file, set) in &sets {
            let report = check(&mut model, set, CHUNK_ROWS)?;
            results.push(FileResult {
                file: file.clone(),
                device: request.name(),
                rows: report.rows,
                failures: report.failures,
                max_abs_diff: report.max_abs_diff,
                max_kl: report.max_kl,
                passed: report.passed(),
            });
        }
    }
    let passed = !results.is_empty() && results.iter().all(|result| result.passed);
    Ok(ParitySummary {
        checkpoint: dir.display().to_string(),
        results,
        skipped,
        passed,
    })
}
