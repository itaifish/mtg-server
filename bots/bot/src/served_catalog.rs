//! A catalog whose latest checkpoint is the one the inference service
//! serves. The learner names a checkpoint in `latest.json` once its parity
//! checks pass on the CPU, and the service checks the same checkpoint again
//! on the GPU. A checkpoint can pass the first check and fail the second.
//! The service then keeps serving the checkpoint before it, and refuses
//! every request that names the failed one. An actor that pinned
//! `latest.json` would fail every policy call until it exits. So a self-play
//! actor plays the service's latest checkpoint and reads only the past pool
//! from the store.

use std::time::{Duration, Instant};

use mtg_bots_contract::episode::CheckpointId;

use crate::catalog::{Catalog, CatalogError, Checkpoints};
use crate::policy::remote::RemotePolicy;
use crate::policy::PolicyError;

/// Where the actor learns which checkpoint the inference service serves as
/// its latest.
pub trait ServedLatest {
    /// `None` when the service serves no checkpoint.
    fn served_latest(&mut self) -> Result<Option<CheckpointId>, PolicyError>;
}

impl ServedLatest for RemotePolicy {
    fn served_latest(&mut self) -> Result<Option<CheckpointId>, PolicyError> {
        Ok(self.sessions()?.into_iter().next())
    }
}

pub struct ServedCatalog<C, S> {
    store: C,
    served: S,
    refresh: Duration,
    read_at: Option<Instant>,
    cached: Checkpoints,
}

impl<C: Catalog, S: ServedLatest> ServedCatalog<C, S> {
    pub fn new(store: C, served: S, refresh: Duration) -> Self {
        Self {
            store,
            served,
            refresh,
            read_at: None,
            cached: Checkpoints::default(),
        }
    }
}

impl<C: Catalog, S: ServedLatest> Catalog for ServedCatalog<C, S> {
    fn checkpoints(&mut self) -> Result<&Checkpoints, CatalogError> {
        let stale = self
            .read_at
            .is_none_or(|read_at| read_at.elapsed() >= self.refresh);
        if stale {
            self.cached.past = self.store.checkpoints()?.past.clone();
            match self.served.served_latest() {
                Ok(latest) => self.cached.latest = latest,
                // A failed read keeps the last latest. If the service is
                // down, the policy calls fail and the actor exits.
                Err(error) => {
                    tracing::warn!(
                        "cannot read the inference service's latest checkpoint: {error}"
                    );
                }
            }
            self.read_at = Some(Instant::now());
        }
        Ok(&self.cached)
    }
}
