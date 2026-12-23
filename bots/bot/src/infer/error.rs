//! Why a checkpoint could not be loaded, and why a request failed as a whole.
//! A row the network could not score fails alone, as `scoring::RowError`.

use std::io;
use std::path::PathBuf;

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ContractError;
use thiserror::Error;
use tonic::{Code, Status};

use crate::infer::batcher::BatchError;
use crate::infer::model::ModelError;
use crate::infer::parity::ParityReport;
use crate::store::StoreError;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("checkpoint {0} has no directory under the checkpoint root")]
    NotFound(CheckpointId),
    #[error("checkpoint {0} is neither under the checkpoint root nor in S3")]
    NotFetched(CheckpointId),
    #[error("cannot fetch the checkpoint from S3: {0}")]
    Fetch(#[from] StoreError),
    #[error("cannot read {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path} is not a checkpoint pointer: {source}")]
    Pointer {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("cannot start ONNX Runtime: {0}")]
    Environment(String),
    #[error("ONNX Runtime cannot load {path}: {message}")]
    Runtime { path: PathBuf, message: String },
    #[error("cannot read the ONNX Runtime profile {path}: {message}")]
    Profile { path: PathBuf, message: String },
    #[error(
        "ONNX Runtime runs nodes of {path} with floating-point data off the GPU, \
         and only shape arithmetic may run on the CPU: {nodes}"
    )]
    Placement { path: PathBuf, nodes: String },
    #[error("the network has no input named {0:?}, which schema.json requires")]
    MissingInput(&'static str),
    #[error("the network has an input named {0:?}, which schema.json does not list")]
    ExtraInput(String),
    #[error(
        "the network's inputs are {found:?}, and schema.json lists them in the order {expected:?}"
    )]
    InputOrder {
        expected: Vec<&'static str>,
        found: Vec<String>,
    },
    #[error("the network has no output named {0:?}, which schema.json requires")]
    MissingOutput(&'static str),
    #[error("checkpoint {checkpoint} has no parity file, and parity is required")]
    MissingParity { checkpoint: CheckpointId },
    #[error("checkpoint {checkpoint} failed parity: {report}")]
    Parity {
        checkpoint: CheckpointId,
        report: ParityReport,
    },
    #[error("the network failed during the parity check: {0}")]
    ParityRun(#[from] ModelError),
    #[error("the parity file {path} is invalid: {message}")]
    ParityFile { path: PathBuf, message: String },
    #[error(transparent)]
    Contract(#[from] ContractError),
    #[error("the checkpoint loader stopped: {0}")]
    Task(String),
}

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("bad checkpoint id: {0}")]
    CheckpointId(ContractError),
    #[error("bad observations: {0}")]
    Observations(ContractError),
    #[error("{uniforms} uniform draws for {rows} rows; a sampled request needs one per row")]
    UniformCount { rows: usize, uniforms: usize },
    #[error("checkpoint {checkpoint} cannot serve the request's compatibility stamp: {source}")]
    StampDiffers {
        checkpoint: CheckpointId,
        source: ContractError,
    },
    #[error("cannot serve the checkpoint: {0}")]
    Load(#[from] LoadError),
    #[error(transparent)]
    Batch(#[from] BatchError),
}

impl ServiceError {
    pub fn code(&self) -> Code {
        match self {
            Self::CheckpointId(_)
            | Self::Observations(_)
            | Self::UniformCount { .. }
            | Self::StampDiffers { .. } => Code::InvalidArgument,
            Self::Load(LoadError::NotFound(_) | LoadError::NotFetched(_)) => Code::NotFound,
            Self::Load(_) => Code::FailedPrecondition,
            Self::Batch(_) => Code::Internal,
        }
    }
}

impl From<ServiceError> for Status {
    fn from(error: ServiceError) -> Self {
        Status::new(error.code(), error.to_string())
    }
}
