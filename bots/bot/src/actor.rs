//! `mtg-bot actor`: plays many games at once through a `GameTable` and
//! writes their episodes to shards.

use std::collections::BTreeMap;
use std::io::Write;
use std::mem::take;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::catalog::{Catalog, CatalogError};
use crate::clock::Clock;
use crate::game::{Failure, Game, GameSettings};
use crate::metrics::ActorMetrics;
use crate::policy::{Policy, PolicyError};
use crate::schedule::{Schedule, ScheduleError};
use crate::shard::{ClosedShard, ShardError, ShardSink};
use crate::spot::StopFlag;
use crate::store::StoreError;
use crate::table::{Choice, Ended, GameTable};
use crate::throttle::Throttle;

/// The spec's actor settings.
pub mod defaults {
    use std::time::Duration;

    /// Games one actor process holds at once.
    pub const GAMES_IN_FLIGHT: usize = 128;
    /// How long the games in flight may run on after a stop. The host gives
    /// a stopped container 60 seconds, and the shard flush needs the rest.
    pub const DRAIN: Duration = Duration::from_secs(45);
    pub const METRICS_INTERVAL: Duration = Duration::from_secs(60);
    /// How long to wait before asking again for a first checkpoint, or
    /// before retrying a failed policy call.
    pub const RETRY_WAIT: Duration = Duration::from_secs(1);
    /// Policy calls that may fail in a row before the actor exits, so
    /// systemd restarts it against a fresh endpoint.
    pub const MAX_POLICY_FAILURES: u32 = 120;
    /// The most time one round spends advancing games before the actor
    /// checks for a stop and ticks the open shard. The shard closes every 30
    /// seconds and the drain is 45 seconds, so a round must be much shorter.
    pub const ADVANCE_BUDGET: Duration = Duration::from_secs(1);
}

#[derive(Debug, Clone)]
pub struct ActorSettings {
    pub games_in_flight: usize,
    pub game: GameSettings,
    pub drain: Duration,
    pub metrics_interval: Duration,
    pub retry_wait: Duration,
    pub max_policy_failures: u32,
    pub advance_budget: Duration,
    /// Stop starting games after this many, for tests and benchmarks.
    pub max_games: Option<u64>,
}

#[derive(Debug, Error)]
pub enum ActorError {
    #[error(transparent)]
    Schedule(#[from] ScheduleError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Shard(#[from] ShardError),
    #[error("the policy failed {failures} times in a row; the last error: {last}")]
    Policy { failures: u32, last: PolicyError },
    #[error("cannot write a metrics record: {0}")]
    Metrics(String),
}

/// What a finished actor did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActorSummary {
    pub games_started: u64,
    pub games_finished: u64,
    pub episodes: u64,
    pub shards: u64,
    pub failures: BTreeMap<Failure, u64>,
    /// Games still in flight when the drain time ran out. Their episodes
    /// were dropped.
    pub cut_off: u64,
}

pub struct Actor<P: Policy, C: Catalog> {
    pub schedule: Schedule,
    pub settings: ActorSettings,
    pub policy: P,
    pub catalog: C,
    pub sink: ShardSink,
    pub clock: Arc<dyn Clock>,
    pub stop: StopFlag,
    pub metrics_out: Box<dyn Write>,
    /// Stops new games while the learner is behind, for a self-play actor.
    pub throttle: Option<Throttle>,
}

struct Run {
    table: GameTable,
    next_game: u64,
    summary: ActorSummary,
    metrics: ActorMetrics,
    metrics_since: Instant,
    policy_failures: u32,
    ended: Vec<Ended>,
    /// Why the last attempt to start a game started none, if it did.
    held_back: Option<HeldBack>,
}

/// Why an actor with a free slot starts no game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldBack {
    Throttled,
    NoCheckpoint,
}

impl<P: Policy, C: Catalog> Actor<P, C> {
    fn starting(&self, run: &Run) -> bool {
        !self.stop.requested()
            && self
                .settings
                .max_games
                .is_none_or(|max| run.next_game < max)
    }

    /// Fills free slots with new games. Returns false when the learner has
    /// published no checkpoint yet or the throttle holds new games back.
    fn fill(&mut self, run: &mut Run) -> Result<bool, ActorError> {
        run.held_back = None;
        while run.table.free() > 0 && self.starting(run) {
            if !self.throttle_allows(run) {
                run.held_back = Some(HeldBack::Throttled);
                return Ok(false);
            }
            let checkpoints = self.catalog.checkpoints()?;
            let spec = match self
                .schedule
                .game(run.next_game, checkpoints, self.clock.unix_ms())
            {
                Ok(spec) => spec,
                Err(ScheduleError::NoCheckpoint) => {
                    run.held_back = Some(HeldBack::NoCheckpoint);
                    return Ok(false);
                }
                Err(error) => return Err(error.into()),
            };
            run.next_game += 1;
            run.summary.games_started += 1;
            match Game::new(spec, &self.settings.game) {
                Ok(game) => run.table.insert(game),
                Err(error) => self.failed(run, error.failure(), &error.to_string()),
            }
        }
        Ok(true)
    }

    /// Asks the throttle before each game, so a game just started reserves
    /// its rows before the next one is considered.
    fn throttle_allows(&mut self, run: &Run) -> bool {
        let Some(throttle) = &mut self.throttle else {
            return true;
        };
        let in_flight = run.table.recorded_decisions();
        throttle.allows(Instant::now(), self.sink.open_rows(), &in_flight)
    }

    fn failed(&mut self, run: &mut Run, failure: Failure, message: &str) {
        tracing::warn!("game given up ({failure:?}): {message}");
        *run.summary.failures.entry(failure).or_default() += 1;
        run.metrics.game_failed(failure);
    }

    fn collect(&mut self, run: &mut Run) -> Result<(), ActorError> {
        for ended in take(&mut run.ended) {
            match ended {
                Ended::Finished(finished) => {
                    let decisions = finished
                        .decisions
                        .iter()
                        .map(|count| u64::from(*count))
                        .sum();
                    match &finished.spec.scenario {
                        Some(scripted) => run
                            .metrics
                            .scenario_game_finished(scripted.scenario.kind(), decisions),
                        None => run
                            .metrics
                            .game_finished(decisions, finished.outcome.turn_cap),
                    }
                    run.metrics.tokens_dropped(finished.dropped_tokens());
                    run.summary.games_finished += 1;
                    if let Some(throttle) = &mut self.throttle {
                        let rows = finished
                            .episodes
                            .iter()
                            .map(|episode| episode.steps().decisions().count())
                            .sum::<usize>();
                        throttle.finished(u64::try_from(rows).unwrap_or(u64::MAX));
                    }
                    let closed = self.sink.add(&finished);
                    self.closed(run, closed)?;
                }
                Ended::Abandoned(abandoned) => {
                    self.failed(run, abandoned.failure, &abandoned.message);
                }
            }
        }
        Ok(())
    }

    fn closed(
        &mut self,
        run: &mut Run,
        closed: Result<Option<ClosedShard>, ShardError>,
    ) -> Result<(), ActorError> {
        match closed {
            Ok(Some(shard)) => {
                if let Some(throttle) = &mut self.throttle {
                    throttle.wrote(shard.sequence, shard.rows);
                }
                run.summary.shards += 1;
                run.summary.episodes += u64::try_from(shard.episodes).unwrap_or(u64::MAX);
                run.metrics.shard_closed(shard.episodes, shard.bytes);
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(ShardError::Store(StoreError::Put { key, message })) => {
                tracing::error!("cannot put {key}: {message}");
                run.metrics.upload_failed();
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    fn decide(&mut self, run: &mut Run) -> Result<(), ActorError> {
        match run
            .table
            .decide(&mut self.policy, Choice::Sample, &mut run.ended)
        {
            Ok(calls) => {
                run.policy_failures = 0;
                for call in calls {
                    run.metrics.policy_called(call.rows, call.latency);
                }
                Ok(())
            }
            Err(error) => {
                run.policy_failures += 1;
                tracing::warn!("policy call failed: {error}");
                if run.policy_failures >= self.settings.max_policy_failures {
                    return Err(ActorError::Policy {
                        failures: run.policy_failures,
                        last: error,
                    });
                }
                thread::sleep(self.settings.retry_wait);
                Ok(())
            }
        }
    }

    fn report(&mut self, run: &mut Run, force: bool) -> Result<(), ActorError> {
        let window = run.metrics_since.elapsed();
        if !force && window < self.settings.metrics_interval {
            return Ok(());
        }
        let backlog = self
            .throttle
            .as_mut()
            .map(|throttle| throttle.take(Instant::now()));
        match (run.held_back, backlog) {
            (Some(HeldBack::Throttled), Some(backlog)) => tracing::warn!(
                "the throttle holds new games back: {} unread rows in {} shards and {} pending rows",
                backlog.unread_rows,
                backlog.unread_shards,
                backlog.pending_rows
            ),
            (Some(HeldBack::NoCheckpoint), _) => {
                tracing::warn!("no checkpoint to play yet");
            }
            _ => {}
        }
        if let Some(backlog) = backlog {
            run.metrics.backlog(backlog);
        }
        let record = run.metrics.take(window, self.clock.unix_ms());
        run.metrics_since = Instant::now();
        writeln!(self.metrics_out, "{record}")
            .and_then(|()| self.metrics_out.flush())
            .map_err(|error| ActorError::Metrics(error.to_string()))
    }

    /// Plays until stopped or until `max_games` games have started and
    /// ended, then flushes the open shard.
    pub fn run(mut self) -> Result<ActorSummary, ActorError> {
        let mut run = Run {
            table: GameTable::new(self.settings.games_in_flight),
            next_game: 0,
            summary: ActorSummary::default(),
            metrics: ActorMetrics::default(),
            metrics_since: Instant::now(),
            policy_failures: 0,
            ended: vec![],
            held_back: None,
        };
        let mut drain_until: Option<Instant> = None;
        loop {
            if self.stop.requested() && drain_until.is_none() {
                drain_until = Some(Instant::now() + self.settings.drain);
            }
            let ready = self.fill(&mut run)?;
            let budget = self.settings.advance_budget;
            run.table.advance_for(&mut run.ended, budget);
            self.decide(&mut run)?;
            run.table.advance_for(&mut run.ended, budget);
            self.collect(&mut run)?;
            let closed = self.sink.tick();
            self.closed(&mut run, closed)?;
            self.report(&mut run, false)?;
            let in_flight = run.table.in_flight();
            if in_flight == 0 && !self.starting(&run) {
                break;
            }
            if drain_until.is_some_and(|until| Instant::now() >= until) {
                run.summary.cut_off = u64::try_from(run.table.clear()).unwrap_or(u64::MAX);
                break;
            }
            if in_flight == 0 && !ready {
                thread::sleep(self.settings.retry_wait);
            }
        }
        let closed = self.sink.flush();
        self.closed(&mut run, closed)?;
        self.report(&mut run, true)?;
        Ok(run.summary)
    }
}
