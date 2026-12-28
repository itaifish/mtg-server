//! Actor metrics, printed to stdout as CloudWatch embedded metric format
//! records in the `MtgBots` namespace. The container's log driver ships
//! stdout to CloudWatch Logs, which turns each record into metrics.

use std::time::Duration;

use hdrhistogram::Histogram;
use serde_json::{json, Map, Value};

use crate::game::Failure;
use crate::scenario::Kind;
use crate::throttle::Backlog;

pub mod names {
    pub const NAMESPACE: &str = "MtgBots";
    pub const GAMES_PER_SECOND: &str = "GamesPerSecond";
    pub const DECISIONS_PER_SECOND: &str = "DecisionsPerSecond";
    pub const REFUSAL_RATE: &str = "RefusalRate";
    pub const TIMEOUT_RATE: &str = "TimeoutRate";
    pub const TRAJECTORY_BYTES: &str = "TrajectoryBytes";
    pub const INFERENCE_LATENCY_P99: &str = "InferenceLatencyP99";
    pub const ENCODER_OVERFLOWS: &str = "EncoderOverflows";
    pub const ENCODER_TRUNCATIONS: &str = "EncoderTruncations";
    pub const ENV_FAULTS: &str = "EnvFault";
    pub const BC_UNMAPPABLE: &str = "BcUnmappable";
    pub const BOT_FAILURES: &str = "BotFailures";
    pub const REFUSALS: &str = "Refusals";
    pub const ACTOR_BUGS: &str = "ActorBugs";
    pub const EPISODES: &str = "EpisodesWritten";
    pub const UPLOAD_FAILURES: &str = "UploadFailures";
    pub const UNREAD_SHARDS: &str = "LearnerBacklogShards";
    pub const UNREAD_ROWS: &str = "LearnerBacklogRows";
    pub const PENDING_ROWS: &str = "PendingRows";
    pub const THROTTLED_SECONDS: &str = "ThrottledSeconds";
    pub const LINE_SCENARIO_GAMES: &str = "LineScenarioGames";
    pub const RECIPE_SCENARIO_GAMES: &str = "RecipeScenarioGames";
}

mod units {
    pub const COUNT: &str = "Count";
    pub const COUNT_PER_SECOND: &str = "Count/Second";
    pub const BYTES: &str = "Bytes";
    pub const MILLISECONDS: &str = "Milliseconds";
    pub const SECONDS: &str = "Seconds";
    pub const NONE: &str = "None";
}

const P99: f64 = 99.0;
const MICROS_PER_MILLI: f64 = 1_000.0;
const HISTOGRAM_DIGITS: u8 = 3;
/// A minute is far past any latency an actor should see.
const MAX_LATENCY_US: u64 = 60_000_000;

/// The counter each failure adds to.
const FAILURE_METRICS: [(Failure, &str); 6] = [
    (Failure::EnvFault, names::ENV_FAULTS),
    (Failure::EncoderOverflow, names::ENCODER_OVERFLOWS),
    (Failure::BcUnmappable, names::BC_UNMAPPABLE),
    (Failure::BotFailure, names::BOT_FAILURES),
    (Failure::Refusal, names::REFUSALS),
    (Failure::Bug, names::ACTOR_BUGS),
];

/// The counter of the finished scenario games of each kind, indexed by
/// `Kind::index`.
const SCENARIO_METRICS: [&str; Kind::ALL.len()] =
    [names::LINE_SCENARIO_GAMES, names::RECIPE_SCENARIO_GAMES];

/// The counts since the last report.
pub struct ActorMetrics {
    /// The finished games that started at their first decision.
    games: u64,
    /// The finished scenario games, indexed by `Kind::index`.
    scenario_games: [u64; Kind::ALL.len()],
    turn_caps: u64,
    decisions: u64,
    rows: u64,
    trajectory_bytes: u64,
    episodes: u64,
    upload_failures: u64,
    dropped_tokens: u64,
    failures: [u64; FAILURE_METRICS.len()],
    latency_us: Histogram<u64>,
    /// The learner backlog, for an actor with a throttle.
    backlog: Option<Backlog>,
}

fn latency_histogram() -> Histogram<u64> {
    Histogram::new_with_bounds(1, MAX_LATENCY_US, HISTOGRAM_DIGITS)
        .expect("the bounds and three significant digits are valid")
}

impl Default for ActorMetrics {
    fn default() -> Self {
        Self {
            games: 0,
            scenario_games: [0; Kind::ALL.len()],
            turn_caps: 0,
            decisions: 0,
            rows: 0,
            trajectory_bytes: 0,
            episodes: 0,
            upload_failures: 0,
            dropped_tokens: 0,
            failures: [0; FAILURE_METRICS.len()],
            latency_us: latency_histogram(),
            backlog: None,
        }
    }
}

fn rate(count: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        count as f64 / total as f64
    }
}

impl ActorMetrics {
    pub fn game_finished(&mut self, decisions: u64, turn_cap: bool) {
        self.games += 1;
        self.decisions += decisions;
        self.turn_caps += u64::from(turn_cap);
    }

    /// A finished scenario game with the decisions its players made after
    /// the takeover. It adds to the game and decision rates. The timeout
    /// rate is over the games that started at their first decision, so a
    /// scenario game never moves it.
    pub fn scenario_game_finished(&mut self, kind: Kind, decisions: u64) {
        self.scenario_games[kind.index()] += 1;
        self.decisions += decisions;
    }

    /// Tokens the encoder's overflow policy dropped from a finished game.
    pub fn tokens_dropped(&mut self, tokens: u64) {
        self.dropped_tokens += tokens;
    }

    pub fn game_failed(&mut self, failure: Failure) {
        let slot = FAILURE_METRICS
            .iter()
            .position(|(known, _)| *known == failure)
            .expect("FAILURE_METRICS lists every failure");
        self.failures[slot] += 1;
    }

    pub fn failures(&self, failure: Failure) -> u64 {
        FAILURE_METRICS
            .iter()
            .position(|(known, _)| *known == failure)
            .map_or(0, |slot| self.failures[slot])
    }

    pub fn policy_called(&mut self, rows: usize, latency: Duration) {
        self.rows += u64::try_from(rows).unwrap_or(u64::MAX);
        let micros = u64::try_from(latency.as_micros()).unwrap_or(u64::MAX);
        self.latency_us.saturating_record(micros);
    }

    pub fn shard_closed(&mut self, episodes: usize, bytes: usize) {
        self.episodes += u64::try_from(episodes).unwrap_or(u64::MAX);
        self.trajectory_bytes += u64::try_from(bytes).unwrap_or(u64::MAX);
    }

    pub fn upload_failed(&mut self) {
        self.upload_failures += 1;
    }

    pub fn backlog(&mut self, backlog: Backlog) {
        self.backlog = Some(backlog);
    }

    /// Every finished game, scenario games included.
    pub fn games(&self) -> u64 {
        self.games + self.scenario_games.iter().sum::<u64>()
    }

    /// One EMF record for the counts over `window`, after which the counts
    /// start again from zero.
    pub fn take(&mut self, window: Duration, timestamp_ms: u64) -> Value {
        let seconds = window.as_secs_f64().max(f64::MIN_POSITIVE);
        let refusals = self.failures(Failure::Refusal);
        let mut metrics: Vec<(&str, &str, Value)> = vec![
            (
                names::GAMES_PER_SECOND,
                units::COUNT_PER_SECOND,
                json!(self.games() as f64 / seconds),
            ),
            (
                names::DECISIONS_PER_SECOND,
                units::COUNT_PER_SECOND,
                json!(self.decisions as f64 / seconds),
            ),
            (
                names::REFUSAL_RATE,
                units::NONE,
                json!(rate(refusals, self.rows)),
            ),
            (
                names::TIMEOUT_RATE,
                units::NONE,
                json!(rate(self.turn_caps, self.games)),
            ),
            (
                names::TRAJECTORY_BYTES,
                units::BYTES,
                json!(self.trajectory_bytes),
            ),
            (
                names::INFERENCE_LATENCY_P99,
                units::MILLISECONDS,
                json!(self.latency_us.value_at_percentile(P99) as f64 / MICROS_PER_MILLI),
            ),
            (names::EPISODES, units::COUNT, json!(self.episodes)),
            (
                names::UPLOAD_FAILURES,
                units::COUNT,
                json!(self.upload_failures),
            ),
            (
                names::ENCODER_TRUNCATIONS,
                units::COUNT,
                json!(self.dropped_tokens),
            ),
        ];
        for ((_, name), count) in FAILURE_METRICS.iter().zip(self.failures) {
            metrics.push((name, units::COUNT, json!(count)));
        }
        for (name, count) in SCENARIO_METRICS.iter().zip(self.scenario_games) {
            metrics.push((name, units::COUNT, json!(count)));
        }
        if let Some(backlog) = self.backlog {
            metrics.extend([
                (
                    names::UNREAD_SHARDS,
                    units::COUNT,
                    json!(backlog.unread_shards),
                ),
                (names::UNREAD_ROWS, units::COUNT, json!(backlog.unread_rows)),
                (
                    names::PENDING_ROWS,
                    units::COUNT,
                    json!(backlog.pending_rows),
                ),
                (
                    names::THROTTLED_SECONDS,
                    units::SECONDS,
                    json!(backlog.paused.as_secs_f64()),
                ),
            ]);
        }
        *self = Self::default();
        emf(&metrics, timestamp_ms)
    }
}

/// One CloudWatch embedded metric format record with no dimensions.
pub fn emf(metrics: &[(&str, &str, Value)], timestamp_ms: u64) -> Value {
    let definitions: Vec<Value> = metrics
        .iter()
        .map(|(name, unit, _)| json!({ "Name": name, "Unit": unit }))
        .collect();
    let mut record = Map::new();
    record.insert(
        "_aws".to_owned(),
        json!({
            "Timestamp": timestamp_ms,
            "CloudWatchMetrics": [{
                "Namespace": names::NAMESPACE,
                "Dimensions": [[]],
                "Metrics": definitions,
            }],
        }),
    );
    for (name, _, value) in metrics {
        record.insert((*name).to_owned(), value.clone());
    }
    Value::Object(record)
}
