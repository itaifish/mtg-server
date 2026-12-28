//! The actor's open shard. Finished games go in whole; a shard closes after
//! `max_episodes` episodes or `max_age`, and is then put to the store with
//! its episode log. A shard is written in memory and put in one request,
//! so a killed actor leaves no part of a shard, and no part of an episode,
//! in the store.

use std::io::{Error as IoError, Write};
use std::time::{Duration, Instant};

use mtg_bots_contract::ids::hex;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::shard::ShardWriter;
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_bots_contract::ContractError;
use mtg_engine::action::LoggedAction;
use serde::Serialize;
use thiserror::Error;
use zstd::Encoder;

use crate::clock::Clock;
use crate::game::FinishedGame;
use crate::store::{DataTag, ObjectStore, StoreError};

/// The spec's shard limits: 256 episodes or 30 seconds.
pub mod limits {
    use std::time::Duration;

    pub const MAX_EPISODES: usize = 256;
    pub const MAX_AGE: Duration = Duration::from_secs(30);
}

/// The store key layout of a run.
pub mod keys {
    pub const RUNS: &str = "runs";
    pub const SHARDS: &str = "shards";
    pub const EPISODES: &str = "episodes";
    pub const CHECKPOINTS: &str = "checkpoints";
    pub const SHARD_SUFFIX: &str = "arrows";
    pub const EPISODE_LOG_SUFFIX: &str = "zst";
    /// Athena-style `yyyy/MM/dd` day partitions.
    pub const DAY_FORMAT: &str = "%Y/%m/%d";
}

/// A shard's sequence number is the actor's start time in milliseconds
/// times this, plus the shards it closed before, so a restarted actor with
/// the same id never reuses a key.
pub const SEQUENCES_PER_START: u64 = 1_000_000;
/// The zstd level of the episode logs.
const EPISODE_LOG_LEVEL: i32 = 3;

#[derive(Debug, Error)]
pub enum ShardError {
    #[error(transparent)]
    Contract(#[from] ContractError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("cannot compress the episode log: {0}")]
    Compress(IoError),
    #[error("cannot write the episode log: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardLimits {
    pub max_episodes: usize,
    pub max_age: Duration,
}

impl Default for ShardLimits {
    fn default() -> Self {
        Self {
            max_episodes: limits::MAX_EPISODES,
            max_age: limits::MAX_AGE,
        }
    }
}

/// One line of an episode log: what a replay of the game needs.
#[derive(Debug, Serialize)]
struct EpisodeLine<'a> {
    episode_id: String,
    game_seed: u64,
    decks: [&'static str; 2],
    players: [String; 2],
    winner: Option<&'static str>,
    turn_cap: bool,
    turns: u32,
    /// The life totals at the end, the seat on the play first.
    life: [i32; 2],
    /// Set for a scenario game only.
    #[serde(skip_serializing_if = "Option::is_none")]
    scenario: Option<ScenarioLine<'a>>,
    actions: &'a [LoggedAction],
}

/// How a scenario game started. `actions` holds its scripted steps too.
#[derive(Debug, Serialize)]
struct ScenarioLine<'a> {
    name: &'a str,
    kind: &'static str,
    storm_seat: &'static str,
    /// The opening the other seat of a recipe played.
    #[serde(skip_serializing_if = "Option::is_none")]
    opponent_opening: Option<&'a str>,
    /// The scenario's steps played before the takeover.
    takeover: usize,
    /// The engine actions of the game before the takeover.
    scripted_actions: usize,
    /// The spells the Storm seat cast on the scenario's last turn, the
    /// scripted ones included.
    last_turn_spells: u32,
}

/// What a closed shard held, for the actor's metrics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedShard {
    pub key: String,
    /// The shard's sequence number, as the learner's cursor names it.
    pub sequence: u64,
    pub episodes: usize,
    /// The decisions of its episodes, which are the rows the learner reads.
    pub rows: u64,
    pub bytes: usize,
}

struct OpenShard {
    writer: ShardWriter<Vec<u8>>,
    episodes: usize,
    rows: u64,
    log: Vec<u8>,
    opened: Instant,
}

pub struct ShardSink {
    metadata: ShardMetadata,
    store: Box<dyn ObjectStore>,
    clock: Box<dyn Clock>,
    limits: ShardLimits,
    first_sequence: u64,
    closed: u64,
    open: Option<OpenShard>,
}

impl ShardSink {
    pub fn new(
        metadata: ShardMetadata,
        store: Box<dyn ObjectStore>,
        clock: Box<dyn Clock>,
        limits: ShardLimits,
    ) -> Self {
        let first_sequence = clock.unix_ms().saturating_mul(SEQUENCES_PER_START);
        Self {
            metadata,
            store,
            clock,
            limits,
            first_sequence,
            closed: 0,
            open: None,
        }
    }

    fn open(&mut self) -> Result<&mut OpenShard, ShardError> {
        if self.open.is_none() {
            self.open = Some(OpenShard {
                writer: ShardWriter::new(Vec::new(), self.metadata.clone())?,
                episodes: 0,
                rows: 0,
                log: Vec::new(),
                opened: Instant::now(),
            });
        }
        Ok(self.open.as_mut().expect("the shard was opened above"))
    }

    /// Adds a game's episodes and its log line. Returns the shard this
    /// closed, if any.
    pub fn add(&mut self, game: &FinishedGame) -> Result<Option<ClosedShard>, ShardError> {
        if game.episodes.is_empty() {
            return Ok(None);
        }
        let line = EpisodeLine {
            episode_id: hex(&game.spec.episode_id.0),
            game_seed: game.spec.game_seed,
            decks: [
                game.spec.matchup.first.preset_id(),
                game.spec.matchup.second.preset_id(),
            ],
            players: game.spec.seats.clone().map(|plan| plan.player.to_string()),
            winner: game.outcome.winner.map(|seat| Seat::NAMES[seat.index()]),
            turn_cap: game.outcome.turn_cap,
            turns: game.outcome.turns,
            life: game.life.life,
            scenario: game.spec.scenario.as_ref().map(|scripted| ScenarioLine {
                name: &scripted.scenario.name,
                kind: scripted.scenario.kind().name(),
                storm_seat: Seat::NAMES[scripted.scenario.storm_seat.index()],
                opponent_opening: scripted.scenario.opponent_opening.as_deref(),
                takeover: scripted.takeover,
                scripted_actions: game.scripted_actions,
                last_turn_spells: game.last_turn_spells,
            }),
            actions: &game.actions,
        };
        let mut text = serde_json::to_vec(&line)?;
        text.push(b'\n');
        let max_episodes = self.limits.max_episodes;
        let open = self.open()?;
        for episode in &game.episodes {
            open.writer.write(episode)?;
            open.rows += u64::try_from(episode.steps().decisions().count()).unwrap_or(u64::MAX);
        }
        open.episodes += game.episodes.len();
        open.log.extend(text);
        if open.episodes >= max_episodes {
            return self.flush();
        }
        Ok(None)
    }

    /// The rows of the shard not yet closed.
    pub fn open_rows(&self) -> u64 {
        self.open.as_ref().map_or(0, |open| open.rows)
    }

    /// Closes the shard if it is older than `max_age`.
    pub fn tick(&mut self) -> Result<Option<ClosedShard>, ShardError> {
        match &self.open {
            Some(open) if open.opened.elapsed() >= self.limits.max_age => self.flush(),
            _ => Ok(None),
        }
    }

    fn key(&self, kind: &str, suffix: &str, sequence: u64) -> String {
        let day = self.clock.now().format(keys::DAY_FORMAT);
        format!(
            "{}/{}/{kind}/{day}/{}-{sequence}.{suffix}",
            keys::RUNS,
            self.metadata.run_id,
            self.metadata.actor_id
        )
    }

    /// Closes and puts the open shard and its episode log.
    pub fn flush(&mut self) -> Result<Option<ClosedShard>, ShardError> {
        let Some(open) = self.open.take() else {
            return Ok(None);
        };
        let sequence = self.first_sequence + self.closed;
        self.closed += 1;
        let bytes = open.writer.finish()?;
        let size = bytes.len();
        let key = self.key(keys::SHARDS, keys::SHARD_SUFFIX, sequence);
        self.store.put(&key, bytes, DataTag::Shard)?;
        let mut encoder =
            Encoder::new(Vec::new(), EPISODE_LOG_LEVEL).map_err(ShardError::Compress)?;
        encoder.write_all(&open.log).map_err(ShardError::Compress)?;
        let log = encoder.finish().map_err(ShardError::Compress)?;
        let log_key = self.key(keys::EPISODES, keys::EPISODE_LOG_SUFFIX, sequence);
        self.store.put(&log_key, log, DataTag::Episode)?;
        Ok(Some(ClosedShard {
            key,
            sequence,
            episodes: open.episodes,
            rows: open.rows,
            bytes: size,
        }))
    }
}
