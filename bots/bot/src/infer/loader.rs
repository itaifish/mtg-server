//! Where checkpoints come from. On disk, the checkpoint root holds
//! `latest.json` and one directory per checkpoint:
//!
//! ```text
//! <root>/latest.json                       {"checkpoint_id": "<run-id>-u00000042"}
//! <root>/<run-id>-u00000042/policy.onnx    the network, stamped in metadata_props
//! <root>/<run-id>-u00000042/parity.arrow   parity rows with the PyTorch outputs
//! ```

use std::cmp::Reverse;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::stamp::Stamp;
use ort::environment::Environment;
use serde::{Deserialize, Serialize};

use crate::infer::config::Device;
use crate::infer::error::LoadError;
use crate::infer::model::Model;
use crate::infer::ort_model::OrtModel;
use crate::infer::parity::{self, ParitySet};

/// The file names in the checkpoint root.
pub mod files {
    pub const LATEST: &str = "latest.json";
    pub const MODEL: &str = "policy.onnx";
    pub const PARITY: &str = "parity.arrow";
}

/// The contents of `latest.json`, which the learner writes last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LatestPointer {
    pub checkpoint_id: String,
}

/// A network ready to be checked, with the stamp it was exported with and
/// its parity rows when the checkpoint has them.
pub struct LoadedCheckpoint {
    pub model: Box<dyn Model>,
    pub stamp: Stamp,
    pub parity: Option<ParitySet>,
}

/// Both calls block, so the service runs them off the async runtime.
pub trait CheckpointSource: Send + Sync + 'static {
    /// The checkpoint `latest.json` names, or `None` before the first one.
    fn latest(&self) -> Result<Option<CheckpointId>, LoadError>;
    fn load(&self, checkpoint: &CheckpointId) -> Result<LoadedCheckpoint, LoadError>;
    /// The checkpoints of the same run with a lower policy version, the
    /// newest first.
    fn earlier(&self, checkpoint: &CheckpointId) -> Result<Vec<CheckpointId>, LoadError>;
}

/// The checkpoints in `candidates` of `checkpoint`'s run with a lower policy
/// version, the newest first.
pub fn earlier_of(
    checkpoint: &CheckpointId,
    candidates: impl IntoIterator<Item = CheckpointId>,
) -> Vec<CheckpointId> {
    let mut earlier: Vec<CheckpointId> = candidates
        .into_iter()
        .filter(|candidate| {
            candidate.run_id() == checkpoint.run_id()
                && candidate.policy_version() < checkpoint.policy_version()
        })
        .collect();
    earlier.sort_by_key(|candidate| Reverse(candidate.policy_version()));
    earlier
}

pub struct DirectorySource {
    root: PathBuf,
    device: Device,
    environment: Environment,
}

impl DirectorySource {
    pub fn new(root: impl Into<PathBuf>, device: Device, environment: Environment) -> Self {
        Self {
            root: root.into(),
            device,
            environment,
        }
    }

    pub fn checkpoint_dir(&self, checkpoint: &CheckpointId) -> PathBuf {
        self.root.join(checkpoint.to_string())
    }

    /// Loads the network and parity rows in `dir`, which holds the files of
    /// one checkpoint wherever it is.
    pub fn load_dir(&self, dir: &Path) -> Result<LoadedCheckpoint, LoadError> {
        let (model, stamp) =
            OrtModel::load(&self.environment, &dir.join(files::MODEL), self.device)?;
        let parity_path = dir.join(files::PARITY);
        let parity = if parity_path.is_file() {
            Some(parity::read(&parity_path)?)
        } else {
            None
        };
        Ok(LoadedCheckpoint {
            model: Box::new(model),
            stamp,
            parity,
        })
    }
}

pub(crate) fn io_error(path: &Path) -> impl Fn(io::Error) -> LoadError + '_ {
    move |source| LoadError::Io {
        path: path.to_owned(),
        source,
    }
}

impl CheckpointSource for DirectorySource {
    fn latest(&self) -> Result<Option<CheckpointId>, LoadError> {
        let path = self.root.join(files::LATEST);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_error(&path)(error)),
        };
        let pointer: LatestPointer =
            serde_json::from_str(&text).map_err(|source| LoadError::Pointer { path, source })?;
        Ok(Some(pointer.checkpoint_id.parse()?))
    }

    fn load(&self, checkpoint: &CheckpointId) -> Result<LoadedCheckpoint, LoadError> {
        let dir = self.checkpoint_dir(checkpoint);
        if !dir.is_dir() {
            return Err(LoadError::NotFound(checkpoint.clone()));
        }
        self.load_dir(&dir)
    }

    /// Names that do not parse as a checkpoint id, such as the learner's
    /// staging and orphan directories, are skipped.
    fn earlier(&self, checkpoint: &CheckpointId) -> Result<Vec<CheckpointId>, LoadError> {
        let entries = fs::read_dir(&self.root).map_err(io_error(&self.root))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io_error(&self.root))?;
            if entry.path().is_dir() {
                names.extend(
                    entry
                        .file_name()
                        .to_str()
                        .and_then(|name| name.parse().ok()),
                );
            }
        }
        Ok(earlier_of(checkpoint, names))
    }
}
