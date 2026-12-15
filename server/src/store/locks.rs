use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

type GameLock = Arc<AsyncMutex<()>>;

/// One lock per game, so that the requests for a game on this server read,
/// change and save it one at a time. A lock is dropped once no request holds
/// or waits for it.
#[derive(Default)]
pub struct GameLocks {
    locks: Arc<Mutex<HashMap<String, GameLock>>>,
}

/// Holds the lock of one game until dropped.
pub struct GameGuard {
    game_id: String,
    lock: GameLock,
    locks: Arc<Mutex<HashMap<String, GameLock>>>,
    guard: Option<OwnedMutexGuard<()>>,
}

impl GameLocks {
    pub async fn lock(&self, game_id: &str) -> GameGuard {
        let lock = self
            .locks
            .lock()
            .expect("game lock map poisoned")
            .entry(game_id.to_string())
            .or_default()
            .clone();
        let guard = lock.clone().lock_owned().await;
        GameGuard {
            game_id: game_id.to_string(),
            lock,
            locks: Arc::clone(&self.locks),
            guard: Some(guard),
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.locks.lock().expect("game lock map poisoned").len()
    }
}

/// The map and this guard each hold one reference. More references mean
/// another request holds or waits for the lock.
const UNSHARED_LOCK_REFERENCES: usize = 2;

impl Drop for GameGuard {
    fn drop(&mut self) {
        self.guard.take();
        let mut locks = self.locks.lock().expect("game lock map poisoned");
        if Arc::strong_count(&self.lock) == UNSHARED_LOCK_REFERENCES {
            locks.remove(&self.game_id);
        }
    }
}
