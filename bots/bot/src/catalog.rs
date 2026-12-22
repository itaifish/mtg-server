//! Which checkpoints an actor may pin: the latest one and the past pool,
//! read from the learner's pointer files in the run's `checkpoints/` prefix
//! and cached for `refresh` so a game start does not read the store.
//!
//! ```text
//! runs/<run-id>/checkpoints/latest.json      {"checkpoint_id": "<run-id>-u00000042", ...}
//! runs/<run-id>/checkpoints/past_pool.json   {"checkpoints": ["<run-id>-u00000010", ...]}
//! ```

use std::time::{Duration, Instant};

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ContractError;
use serde::Deserialize;
use thiserror::Error;

use crate::infer::loader::{files, LatestPointer};
use crate::shard::keys;
use crate::store::{ObjectStore, StoreError};

pub const PAST_POOL: &str = "past_pool.json";
/// The learner publishes a policy after every update, about once a minute.
pub const DEFAULT_REFRESH: Duration = Duration::from_secs(30);

#[derive(Debug, Error)]
pub enum CatalogError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{key} is not valid: {message}")]
    Invalid { key: String, message: String },
}

#[derive(Debug, Deserialize)]
struct PastPool {
    checkpoints: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checkpoints {
    pub latest: Option<CheckpointId>,
    pub past: Vec<CheckpointId>,
}

pub trait Catalog {
    fn checkpoints(&mut self) -> Result<&Checkpoints, CatalogError>;
}

pub struct StoreCatalog {
    store: Box<dyn ObjectStore>,
    prefix: String,
    refresh: Duration,
    read_at: Option<Instant>,
    cached: Checkpoints,
}

impl StoreCatalog {
    pub fn new(store: Box<dyn ObjectStore>, run_id: &str, refresh: Duration) -> Self {
        Self {
            store,
            prefix: format!("{}/{run_id}/{}", keys::RUNS, keys::CHECKPOINTS),
            refresh,
            read_at: None,
            cached: Checkpoints::default(),
        }
    }

    fn read<T: for<'de> Deserialize<'de>>(&self, name: &str) -> Result<Option<T>, CatalogError> {
        let key = format!("{}/{name}", self.prefix);
        let Some(bytes) = self.store.get(&key)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| CatalogError::Invalid {
                key,
                message: error.to_string(),
            })
    }

    fn parse(&self, name: &str, id: &str) -> Result<CheckpointId, CatalogError> {
        id.parse()
            .map_err(|error: ContractError| CatalogError::Invalid {
                key: format!("{}/{name}", self.prefix),
                message: error.to_string(),
            })
    }

    fn reload(&mut self) -> Result<(), CatalogError> {
        let latest = self
            .read::<LatestPointer>(files::LATEST)?
            .map(|pointer| self.parse(files::LATEST, &pointer.checkpoint_id))
            .transpose()?;
        let past = self
            .read::<PastPool>(PAST_POOL)?
            .map_or_else(Vec::new, |pool| pool.checkpoints)
            .iter()
            .map(|id| self.parse(PAST_POOL, id))
            .collect::<Result<_, _>>()?;
        self.cached = Checkpoints { latest, past };
        Ok(())
    }
}

impl Catalog for StoreCatalog {
    fn checkpoints(&mut self) -> Result<&Checkpoints, CatalogError> {
        let stale = self
            .read_at
            .is_none_or(|read_at| read_at.elapsed() >= self.refresh);
        if stale {
            self.reload()?;
            self.read_at = Some(Instant::now());
        }
        Ok(&self.cached)
    }
}

impl<T: Catalog + ?Sized> Catalog for Box<T> {
    fn checkpoints(&mut self) -> Result<&Checkpoints, CatalogError> {
        (**self).checkpoints()
    }
}

/// A fixed set of checkpoints, for evaluation, behavior cloning and tests.
#[derive(Debug, Clone, Default)]
pub struct FixedCatalog(pub Checkpoints);

impl Catalog for FixedCatalog {
    fn checkpoints(&mut self) -> Result<&Checkpoints, CatalogError> {
        Ok(&self.0)
    }
}
