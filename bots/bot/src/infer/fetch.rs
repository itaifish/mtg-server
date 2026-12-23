//! A checkpoint source for a host that keeps only some checkpoints on disk.
//! The learner removes a checkpoint from the checkpoint root once S3 holds
//! it, so a checkpoint missing from the root is fetched from
//! `runs/<run-id>/checkpoints/<checkpoint-id>/` of the run it belongs to.
//! The fetched files go to a temporary directory that is deleted once the
//! network and parity rows are in memory.

use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::episode::CheckpointId;
use tempfile::TempDir;

use crate::infer::error::LoadError;
use crate::infer::loader::{files, io_error, CheckpointSource, DirectorySource, LoadedCheckpoint};
use crate::shard::keys;
use crate::store::ObjectStore;

/// The files the service reads. `state.pt` holds only the learner's state,
/// and a full checkpoint's copy of it is about 100 MB.
const FETCHED: [&str; 2] = [files::MODEL, files::PARITY];

pub struct FetchingSource {
    local: DirectorySource,
    remote: Box<dyn ObjectStore + Sync>,
    scratch: PathBuf,
}

impl FetchingSource {
    /// `scratch` holds each fetch while it loads.
    pub fn new(
        local: DirectorySource,
        remote: Box<dyn ObjectStore + Sync>,
        scratch: impl Into<PathBuf>,
    ) -> Self {
        Self {
            local,
            remote,
            scratch: scratch.into(),
        }
    }

    fn fetch(&self, checkpoint: &CheckpointId) -> Result<LoadedCheckpoint, LoadError> {
        let dir = TempDir::new_in(&self.scratch).map_err(io_error(&self.scratch))?;
        for name in FETCHED {
            if let Some(bytes) = self.remote.get(&remote_key(checkpoint, name))? {
                let path = dir.path().join(name);
                fs::write(&path, bytes).map_err(io_error(&path))?;
            }
        }
        if !dir.path().join(files::MODEL).is_file() {
            return Err(LoadError::NotFetched(checkpoint.clone()));
        }
        tracing::info!(%checkpoint, "fetched a checkpoint that is not on disk from S3");
        self.local.load_dir(dir.path())
    }
}

/// The S3 key of one file of `checkpoint`, under the run that wrote it.
pub fn remote_key(checkpoint: &CheckpointId, name: &str) -> String {
    format!(
        "{}/{}/{}/{checkpoint}/{name}",
        keys::RUNS,
        checkpoint.run_id(),
        keys::CHECKPOINTS
    )
}

impl CheckpointSource for FetchingSource {
    fn latest(&self) -> Result<Option<CheckpointId>, LoadError> {
        self.local.latest()
    }

    /// A load that fails after the learner removed the directory mid-load is
    /// fetched too.
    fn load(&self, checkpoint: &CheckpointId) -> Result<LoadedCheckpoint, LoadError> {
        match self.local.load(checkpoint) {
            Err(_) if !self.local.checkpoint_dir(checkpoint).is_dir() => self.fetch(checkpoint),
            loaded => loaded,
        }
    }

    fn earlier(&self, checkpoint: &CheckpointId) -> Result<Vec<CheckpointId>, LoadError> {
        self.local.earlier(checkpoint)
    }
}
