//! The resident checkpoints: the latest one plus past ones that actors asked
//! for, up to a cap. A checkpoint serves only after its stamp and parity
//! checks pass.
//!
//! Every resident checkpoint has a separate batcher. Replacing the latest
//! checkpoint or evicting a past one removes it from the map, and requests
//! already holding it finish on it, so a swap drops no request.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::stamp::Stamp;
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::spawn_blocking;

use crate::infer::batcher::Batcher;
use crate::infer::config::{BatchLimits, ParityPolicy};
use crate::infer::error::LoadError;
use crate::infer::loader::{CheckpointSource, LoadedCheckpoint};
use crate::infer::metrics::Metrics;
use crate::infer::model::Model;
use crate::infer::parity;

pub struct Resident {
    checkpoint: CheckpointId,
    stamp: Stamp,
    batcher: Batcher,
}

impl Resident {
    pub fn checkpoint(&self) -> &CheckpointId {
        &self.checkpoint
    }

    pub fn stamp(&self) -> &Stamp {
        &self.stamp
    }

    pub fn batcher(&self) -> &Batcher {
        &self.batcher
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionSettings {
    pub batch: BatchLimits,
    pub resident: NonZeroUsize,
    pub parity: ParityPolicy,
}

/// What one look at `latest.json` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    NoCheckpoint,
    Unchanged,
    Swapped(CheckpointId),
}

struct Entry {
    resident: Arc<Resident>,
    last_used: u64,
}

#[derive(Default)]
struct Registry {
    latest: Option<CheckpointId>,
    /// The last checkpoint `latest.json` named that failed to load. The
    /// service does not retry it until `latest.json` names another one.
    rejected: Option<CheckpointId>,
    entries: HashMap<CheckpointId, Entry>,
    clock: u64,
}

impl Registry {
    fn touch(&mut self, checkpoint: &CheckpointId) -> Option<Arc<Resident>> {
        self.clock += 1;
        let clock = self.clock;
        self.entries.get_mut(checkpoint).map(|entry| {
            entry.last_used = clock;
            entry.resident.clone()
        })
    }

    fn evict_to(&mut self, cap: NonZeroUsize) {
        while self.entries.len() > cap.get() {
            let oldest = self
                .entries
                .iter()
                .filter(|(checkpoint, _)| Some(*checkpoint) != self.latest.as_ref())
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(checkpoint, _)| checkpoint.clone());
            match oldest {
                Some(checkpoint) => {
                    self.entries.remove(&checkpoint);
                }
                None => return,
            }
        }
    }
}

pub struct Sessions {
    source: Arc<dyn CheckpointSource>,
    tables: &'static Tables,
    settings: SessionSettings,
    metrics: Arc<Metrics>,
    registry: Mutex<Registry>,
    loading: AsyncMutex<()>,
}

/// Accepts a loaded checkpoint whose stamp the compiled tables accept and
/// whose parity rows pass.
fn gate(
    loaded: LoadedCheckpoint,
    checkpoint: &CheckpointId,
    tables: &Tables,
    settings: SessionSettings,
) -> Result<(Box<dyn Model>, Stamp), LoadError> {
    loaded.stamp.check(tables)?;
    let mut model = loaded.model;
    match (loaded.parity, settings.parity) {
        (Some(set), _) => {
            let report = parity::check(model.as_mut(), &set, settings.batch.max_rows.get())?;
            if !report.passed() {
                return Err(LoadError::Parity {
                    checkpoint: checkpoint.clone(),
                    report,
                });
            }
        }
        (None, ParityPolicy::Required) => {
            return Err(LoadError::MissingParity {
                checkpoint: checkpoint.clone(),
            })
        }
        (None, ParityPolicy::IfPresent) => {}
    }
    Ok((model, loaded.stamp))
}

impl Sessions {
    pub fn new(
        source: Arc<dyn CheckpointSource>,
        tables: &'static Tables,
        settings: SessionSettings,
        metrics: Arc<Metrics>,
    ) -> Self {
        Self {
            source,
            tables,
            settings,
            metrics,
            registry: Mutex::new(Registry::default()),
            loading: AsyncMutex::new(()),
        }
    }

    fn registry(&self) -> MutexGuard<'_, Registry> {
        self.registry.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn latest(&self) -> Option<Arc<Resident>> {
        let mut registry = self.registry();
        let latest = registry.latest.clone()?;
        registry.touch(&latest)
    }

    /// The resident checkpoints, the latest first and then by policy version,
    /// newest first.
    pub fn list(&self) -> Vec<Arc<Resident>> {
        let registry = self.registry();
        let mut residents: Vec<Arc<Resident>> = registry
            .entries
            .values()
            .map(|entry| entry.resident.clone())
            .collect();
        residents.sort_by_key(|resident| {
            (
                Some(resident.checkpoint()) != registry.latest.as_ref(),
                Reverse(resident.checkpoint().policy_version()),
            )
        });
        residents
    }

    async fn admit(&self, checkpoint: &CheckpointId) -> Result<Arc<Resident>, LoadError> {
        let source = self.source.clone();
        let tables = self.tables;
        let settings = self.settings;
        let id = checkpoint.clone();
        let admitted = spawn_blocking(move || {
            source
                .load(&id)
                .and_then(|loaded| gate(loaded, &id, tables, settings))
        })
        .await
        .map_err(|error| LoadError::Task(error.to_string()))
        .and_then(|admitted| admitted);
        match admitted {
            Ok((model, stamp)) => Ok(Arc::new(Resident {
                checkpoint: checkpoint.clone(),
                stamp,
                batcher: Batcher::spawn(model, self.settings.batch, self.metrics.clone()),
            })),
            Err(error) => {
                match error {
                    LoadError::Parity { .. } => self.metrics.parity_failed(),
                    _ => self.metrics.load_failed(),
                }
                Err(error)
            }
        }
    }

    fn install(&self, resident: Arc<Resident>, latest: bool) {
        let mut registry = self.registry();
        registry.clock += 1;
        let checkpoint = resident.checkpoint().clone();
        let last_used = registry.clock;
        if latest {
            registry.latest = Some(checkpoint.clone());
        }
        registry.entries.insert(
            checkpoint,
            Entry {
                resident,
                last_used,
            },
        );
        registry.evict_to(self.settings.resident);
    }

    /// The resident checkpoint, loading a past one from the source when no
    /// session holds it.
    pub async fn resolve(&self, checkpoint: &CheckpointId) -> Result<Arc<Resident>, LoadError> {
        if let Some(resident) = self.registry().touch(checkpoint) {
            return Ok(resident);
        }
        let _loading = self.loading.lock().await;
        if let Some(resident) = self.registry().touch(checkpoint) {
            return Ok(resident);
        }
        let resident = self.admit(checkpoint).await?;
        self.install(resident.clone(), false);
        Ok(resident)
    }

    /// Reads `latest.json` and, when it names a new checkpoint, loads it and
    /// makes it the latest. A checkpoint that fails keeps the previous latest
    /// serving.
    pub async fn refresh(&self) -> Result<Refresh, LoadError> {
        let source = self.source.clone();
        let named = spawn_blocking(move || source.latest())
            .await
            .map_err(|error| LoadError::Task(error.to_string()))??;
        let Some(checkpoint) = named else {
            return Ok(Refresh::NoCheckpoint);
        };
        let seen = |registry: &Registry| {
            [&registry.latest, &registry.rejected].contains(&&Some(checkpoint.clone()))
        };
        let unchanged = seen(&self.registry());
        if unchanged {
            return Ok(Refresh::Unchanged);
        }
        let _loading = self.loading.lock().await;
        let unchanged = seen(&self.registry());
        if unchanged {
            return Ok(Refresh::Unchanged);
        }
        let started = Instant::now();
        let resident = self.registry().touch(&checkpoint);
        let resident = match resident {
            Some(resident) => resident,
            None => self.admit(&checkpoint).await.inspect_err(|_| {
                self.registry().rejected = Some(checkpoint.clone());
            })?,
        };
        self.install(resident, true);
        self.metrics.swapped(started.elapsed());
        Ok(Refresh::Swapped(checkpoint))
    }
}
