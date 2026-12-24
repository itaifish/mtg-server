use std::sync::Arc;

use tokio::sync::Semaphore;
use tokio::task::{spawn_blocking, JoinError};

/// A deployed task has one vCPU, so one decision at a time uses all of it.
/// Without a limit, every bot game waiting on a decision would hold a thread
/// of the blocking pool, and that pool grows to 512 threads.
pub const DECISION_SLOTS: usize = 1;
const CLOSED_MESSAGE: &str = "the decision slots are never closed";

/// Runs the bots' decisions off the async runtime, at most a fixed number at
/// a time. A decision that finds every slot taken waits for one.
#[derive(Clone)]
pub struct DecisionSlots {
    slots: Arc<Semaphore>,
}

impl DecisionSlots {
    pub fn new(slots: usize) -> Self {
        Self {
            slots: Arc::new(Semaphore::new(slots)),
        }
    }

    /// Runs `decide` on the blocking pool once a slot is free.
    pub async fn run<T, F>(&self, decide: F) -> Result<T, JoinError>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        let slot = Arc::clone(&self.slots)
            .acquire_owned()
            .await
            .expect(CLOSED_MESSAGE);
        spawn_blocking(move || {
            let decided = decide();
            drop(slot);
            decided
        })
        .await
    }
}
