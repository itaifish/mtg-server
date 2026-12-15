use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use uuid::Uuid;

/// Matches the game cache TTL in `store.rs`: a game nobody touched for
/// this long no longer counts as active.
pub const ACTIVE_GAME_WINDOW: Duration = Duration::from_secs(30 * 60);

/// The games that had a successful request within `ACTIVE_GAME_WINDOW`.
/// A game id joins only after a successful response, so requests for games
/// that do not exist cannot grow the map.
#[derive(Default)]
pub struct ActiveGames {
    last_seen: Mutex<HashMap<Uuid, Instant>>,
}

impl ActiveGames {
    fn last_seen(&self) -> MutexGuard<'_, HashMap<Uuid, Instant>> {
        // Every update leaves the map valid, so a panic elsewhere cannot
        // leave it half written.
        self.last_seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn touch(&self, game_id: Uuid, now: Instant) {
        self.last_seen().insert(game_id, now);
    }

    /// Forgets the games outside the window and counts the rest.
    pub fn count(&self, now: Instant) -> usize {
        let mut last_seen = self.last_seen();
        last_seen.retain(|_, seen| now.saturating_duration_since(*seen) < ACTIVE_GAME_WINDOW);
        last_seen.len()
    }
}
