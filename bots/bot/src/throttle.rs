//! Keeps an actor from running ahead of the learner. The learner trains on
//! shards in arrival order and drops an episode whose policy is more than
//! `ppo.max_lag` updates old when it reads it. When actors write rows faster
//! than the learner reads them, every shard waits longer than the last, and
//! past that lag most of them are dropped unread.
//!
//! The actor counts the rows of the shards it wrote that the learner's cursor
//! has not consumed, the rows of its open shard, and the rows its games in
//! flight will write. Once that count passes the limit, the actor starts no
//! new game. The games in flight play on, and the actor starts games again
//! once the learner's cursor has caught up.
//!
//! A game in flight counts as the larger of its decisions so far and the
//! mean rows of the games this actor finished. Until the first game ends,
//! that mean is `ThrottleSettings::expected_game_rows`. At the toy gate's
//! sizes, 32 games in flight end with about 6,000 rows, three times the
//! limit, so counting only the decisions made so far lets the actor fill
//! every slot and overshoot the limit once those games end.
//!
//! The games that end first are the short ones. If the mean of the finished
//! games replaced the expected rows at once, one short game could let the
//! actor fill every slot. With 128 slots, a first game of 40 rows lets the
//! actor start games until 128 of them are in flight, and when they end
//! with about 200 rows each the actor holds 25,600 rows against a limit of
//! 8,192. So the mean starts as `ThrottleSettings::prior_games` games of the
//! expected rows, and the finished games take over as they add up.
//!
//! The cursor is the `cursor.json` of the checkpoint `latest.json` names:
//!
//! ```text
//! runs/<run-id>/checkpoints/latest.json                  {"checkpoint_id": "<run-id>-u00000042"}
//! runs/<run-id>/checkpoints/<run-id>-u00000042/cursor.json  {"actors": {"<actor-id>": [[low, high], ...]}}
//! ```
//!
//! The learner publishes a checkpoint after each update, so the cursor moves
//! as often as the learner reads. Every actor pausing at its limit leaves
//! at least `actors x limit` rows for the learner to read, so the limit must
//! be at least the update batch divided by the number of actors, or the
//! learner waits for rows no actor will write.

use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

use serde::Deserialize;
use thiserror::Error;

use crate::infer::loader::{files, LatestPointer};
use crate::shard::keys;
use crate::store::{ObjectStore, StoreError};

pub mod defaults {
    use std::time::Duration;

    /// How often the actor reads the learner's cursor. The learner publishes
    /// at most once a minute at the toy gate's sizes.
    pub const POLL: Duration = Duration::from_secs(5);
    /// The rows a self-play game writes for both seats, before this actor
    /// has finished a game. The toy gate's self-play stage measured 102,492
    /// rows over 498 games.
    pub const EXPECTED_GAME_ROWS: u64 = 206;
}

const CURSOR_FILE: &str = "cursor.json";

#[derive(Debug, Error)]
pub enum CursorError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{key} is not valid: {message}")]
    Invalid { key: String, message: String },
}

/// The shards of one actor the learner has consumed, as inclusive ranges of
/// shard sequence numbers.
pub type Consumed = Vec<(u64, u64)>;

/// Where an actor reads which of its shards the learner has consumed.
pub trait LearnerCursor: Send {
    /// `None` when the learner has published no cursor yet.
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError>;
}

#[derive(Debug, Deserialize)]
struct CursorFile {
    actors: HashMap<String, Vec<(u64, u64)>>,
}

/// The cursor in the run's checkpoint store.
pub struct StoreCursor {
    store: Box<dyn ObjectStore>,
    prefix: String,
    actor_id: String,
}

impl StoreCursor {
    pub fn new(store: Box<dyn ObjectStore>, run_id: &str, actor_id: &str) -> Self {
        Self {
            store,
            prefix: format!("{}/{run_id}/{}", keys::RUNS, keys::CHECKPOINTS),
            actor_id: actor_id.to_owned(),
        }
    }

    fn read<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Result<Option<T>, CursorError> {
        let Some(bytes) = self.store.get(key)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| CursorError::Invalid {
                key: key.to_owned(),
                message: error.to_string(),
            })
    }
}

impl LearnerCursor for StoreCursor {
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError> {
        let latest = format!("{}/{}", self.prefix, files::LATEST);
        let Some(pointer) = self.read::<LatestPointer>(&latest)? else {
            return Ok(None);
        };
        let cursor = format!("{}/{}/{CURSOR_FILE}", self.prefix, pointer.checkpoint_id);
        Ok(self
            .read::<CursorFile>(&cursor)?
            .map(|mut file| file.actors.remove(&self.actor_id).unwrap_or_default()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleSettings {
    /// The most unread rows this actor may have before it stops starting
    /// games.
    pub max_unread_rows: u64,
    pub poll: Duration,
    /// The rows a game in flight counts as until this actor finishes a game.
    pub expected_game_rows: u64,
    /// How many finished games `expected_game_rows` weighs as in the mean.
    pub prior_games: u64,
}

/// What the throttle saw over one metrics window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Backlog {
    pub unread_shards: u64,
    pub unread_rows: u64,
    /// The rows of the open shard and the rows the games in flight will
    /// write.
    pub pending_rows: u64,
    pub paused: Duration,
}

pub struct Throttle {
    settings: ThrottleSettings,
    cursor: Box<dyn LearnerCursor>,
    /// Rows of each shard this actor wrote that the cursor has not consumed,
    /// by sequence number.
    unread: BTreeMap<u64, u64>,
    read_at: Option<Instant>,
    paused_since: Option<Instant>,
    paused: Duration,
    pending: u64,
    finished_games: u64,
    finished_rows: u64,
}

impl Throttle {
    pub fn new(settings: ThrottleSettings, cursor: Box<dyn LearnerCursor>) -> Self {
        Self {
            settings,
            cursor,
            unread: BTreeMap::new(),
            read_at: None,
            paused_since: None,
            paused: Duration::ZERO,
            pending: 0,
            finished_games: 0,
            finished_rows: 0,
        }
    }

    /// Records a finished game and the rows its episodes hold.
    pub fn finished(&mut self, rows: u64) {
        self.finished_games += 1;
        self.finished_rows += rows;
    }

    /// The rows the games in flight will write: each game counts as the
    /// larger of its `decisions` so far and the mean rows of the finished
    /// games and the prior games.
    fn expected_rows(&self, decisions: &[u64]) -> u64 {
        let prior = self.settings.prior_games;
        let rows = self
            .finished_rows
            .saturating_add(prior.saturating_mul(self.settings.expected_game_rows));
        let mean = rows
            .checked_div(self.finished_games.saturating_add(prior))
            .unwrap_or(self.settings.expected_game_rows);
        decisions.iter().map(|so_far| (*so_far).max(mean)).sum()
    }

    /// Records a shard this actor put in the store.
    pub fn wrote(&mut self, sequence: u64, rows: u64) {
        self.unread.insert(sequence, rows);
    }

    fn unread_rows(&self) -> u64 {
        self.unread.values().sum()
    }

    fn refresh(&mut self, now: Instant) {
        if self
            .read_at
            .is_some_and(|read_at| now.duration_since(read_at) < self.settings.poll)
        {
            return;
        }
        self.read_at = Some(now);
        match self.cursor.consumed() {
            Ok(Some(consumed)) => {
                self.unread.retain(|sequence, _| {
                    !consumed
                        .iter()
                        .any(|(low, high)| (*low..=*high).contains(sequence))
                });
            }
            Ok(None) => {}
            // A failed read keeps the last count, so a store outage neither
            // stops the actor for good nor lets it run ahead.
            Err(error) => tracing::warn!("cannot read the learner's cursor: {error}"),
        }
    }

    /// True when the actor may start a game at `now`. `open_rows` is the
    /// rows of the open shard and `in_flight` the decisions so far of each
    /// game in flight.
    pub fn allows(&mut self, now: Instant, open_rows: u64, in_flight: &[u64]) -> bool {
        self.refresh(now);
        let pending = open_rows.saturating_add(self.expected_rows(in_flight));
        self.pending = pending;
        let allowed = self.unread_rows().saturating_add(pending) <= self.settings.max_unread_rows;
        match (allowed, self.paused_since) {
            (false, None) => self.paused_since = Some(now),
            (true, Some(since)) => {
                self.paused += now.duration_since(since);
                self.paused_since = None;
            }
            _ => {}
        }
        allowed
    }

    /// The backlog now and the time spent paused since the last call.
    pub fn take(&mut self, now: Instant) -> Backlog {
        if let Some(since) = self.paused_since {
            self.paused += now.duration_since(since);
            self.paused_since = Some(now);
        }
        let backlog = Backlog {
            unread_shards: u64::try_from(self.unread.len()).unwrap_or(u64::MAX),
            unread_rows: self.unread_rows(),
            pending_rows: self.pending,
            paused: self.paused,
        };
        self.paused = Duration::ZERO;
        backlog
    }
}
