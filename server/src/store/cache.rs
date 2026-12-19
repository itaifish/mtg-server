use std::collections::HashMap;
use std::time::{Duration, Instant};

use mtg_engine::game::state::GameStatus;

use super::StoredGame;

struct CacheEntry {
    game: StoredGame,
    last_used: Instant,
}

/// Recently used games, bounded by age and by count. A finished game takes
/// no more writes, so it is never kept.
pub struct GameCache {
    entries: HashMap<String, CacheEntry>,
    ttl: Duration,
    capacity: usize,
}

impl GameCache {
    pub fn new(ttl: Duration, capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            ttl,
            capacity,
        }
    }

    pub fn get(&mut self, game_id: &str, now: Instant) -> Option<StoredGame> {
        let ttl = self.ttl;
        let entry = self.entries.get_mut(game_id)?;
        if now.saturating_duration_since(entry.last_used) > ttl {
            self.entries.remove(game_id);
            return None;
        }
        entry.last_used = now;
        Some(entry.game.clone())
    }

    /// Keeps `game` unless the cache already holds a newer version of it.
    pub fn put(&mut self, game: StoredGame, now: Instant) {
        let game_id = game.state.game_id.clone();
        if game.state.status == GameStatus::Finished {
            self.entries.remove(&game_id);
            return;
        }
        if self
            .entries
            .get(&game_id)
            .is_some_and(|cached| cached.game.version > game.version)
        {
            return;
        }
        self.entries.insert(
            game_id,
            CacheEntry {
                game,
                last_used: now,
            },
        );
        self.evict(now);
    }

    pub fn remove(&mut self, game_id: &str) {
        self.entries.remove(game_id);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    fn evict(&mut self, now: Instant) {
        let ttl = self.ttl;
        self.entries
            .retain(|_, entry| now.saturating_duration_since(entry.last_used) <= ttl);
        while self.entries.len() > self.capacity {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(game_id, _)| game_id.clone())
            else {
                return;
            };
            self.entries.remove(&oldest);
        }
    }
}
