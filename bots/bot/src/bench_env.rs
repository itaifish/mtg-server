//! `mtg-bot bench-env`: plays scripted games of each seat-cell for a fixed
//! time, encodes every decision of every purposeful seat, and reports what
//! Step 2 of the experiment needs to compute `U`: games per second per
//! core, decisions per seat, the forced and macro shares, the oracle's
//! search nodes, token and candidate histograms and the bytes of an
//! encoded game.
//!
//! A thread stops at its deadline, in the middle of a game if it has to,
//! and only games that end before the deadline count. Each cell then takes
//! its seconds plus at most one action, however long a game runs.

use std::collections::BTreeMap;
use std::thread;
use std::time::{Duration, Instant};

use mtg_bots_contract::episode::Episode;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::shard::ShardWriter;
use mtg_bots_contract::vocab::Mode;
use mtg_bots_contract::ContractError;
use mtg_encode::Histogram;
use mtg_env::{Matchup, MACRO_VERSION};
use serde::Serialize;

use crate::decks::cell_label;
use crate::game::{Failure, Game, GameError, GameSettings, GameSpec, SeatPlan};
use crate::players::{BotKind, Player};
use crate::seeds::episode_id;

const BENCH_RUN: &str = "bench-env";
const BENCH_ACTOR: &str = "bench";
const ENGINE_COMMIT_UNKNOWN: &str = "unknown";
/// Thread `t` plays seeds from `t` times this, so threads never repeat a
/// game.
const SEEDS_PER_THREAD: u64 = 1_000_000_000;
const QUANTILES: [(&str, f64); 3] = [("p50", 0.5), ("p90", 0.9), ("p99", 0.99)];

#[derive(Debug, Clone)]
pub struct BenchOptions {
    pub seconds: f64,
    /// One game loop per thread, so a thread stands for one core.
    pub threads: usize,
    pub cells: Vec<Matchup>,
    pub bot: BotKind,
    pub settings: GameSettings,
    pub first_seed: u64,
    pub engine_commit: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HistogramSummary {
    pub samples: u64,
    pub mean: f64,
    pub quantiles: BTreeMap<String, usize>,
    pub max: usize,
    /// Each size with its count.
    pub buckets: Vec<(usize, u64)>,
}

impl HistogramSummary {
    fn of(histogram: &Histogram) -> Self {
        Self {
            samples: histogram.samples(),
            mean: histogram.mean().unwrap_or_default(),
            quantiles: QUANTILES
                .iter()
                .map(|(name, quantile)| {
                    (
                        (*name).to_owned(),
                        histogram.quantile(*quantile).unwrap_or_default(),
                    )
                })
                .collect(),
            max: histogram.max().unwrap_or_default(),
            buckets: histogram.buckets().collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CellReport {
    pub cell: String,
    pub threads: usize,
    pub seconds: f64,
    pub games: u64,
    /// Finished games per second per thread.
    pub games_per_second_per_core: f64,
    /// Non-forced decisions per game, play seat then draw seat.
    pub decisions_per_seat: [f64; 2],
    pub forced_share: f64,
    pub macro_share: f64,
    pub oracle_nodes_per_game: f64,
    pub most_oracle_nodes: u32,
    pub turn_caps: u64,
    /// Games still in play at the deadline, which do not count.
    pub games_cut_at_deadline: u64,
    /// The longest game that ended, in seconds.
    pub slowest_game_seconds: f64,
    /// Games given up, by reason.
    pub failures: BTreeMap<String, u64>,
    pub tokens: HistogramSummary,
    /// Tokens the overflow policy dropped, over every encoded decision, and
    /// the decisions that lost any.
    pub dropped_tokens: u64,
    pub truncated_decisions: u64,
    pub candidates: HistogramSummary,
    /// Shard bytes of one game's episodes, zstd compressed.
    pub bytes_per_encoded_game: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BenchReport {
    pub bot: String,
    pub cells: Vec<CellReport>,
    /// Games per second per core when each game draws its seat-cell
    /// uniformly: the reciprocal of the mean seconds per game over cells.
    pub g_core: f64,
    /// Decisions per seat per game, over both seats and every cell.
    pub d: f64,
}

#[derive(Default)]
struct Totals {
    games: u64,
    failures: BTreeMap<Failure, u64>,
    turn_caps: u64,
    cut_at_deadline: u64,
    slowest_game_seconds: f64,
    decisions: [u64; 2],
    forced: u64,
    macro_paid: u64,
    oracle_nodes: u64,
    most_oracle_nodes: u32,
    tokens: Histogram,
    dropped_tokens: u64,
    truncated_decisions: u64,
    candidates: Histogram,
    shard_bytes: u64,
    encoded_games: u64,
}

impl Totals {
    fn merge(&mut self, other: Self) {
        self.games += other.games;
        for (failure, count) in other.failures {
            *self.failures.entry(failure).or_default() += count;
        }
        self.turn_caps += other.turn_caps;
        self.cut_at_deadline += other.cut_at_deadline;
        self.slowest_game_seconds = self.slowest_game_seconds.max(other.slowest_game_seconds);
        for (total, count) in self.decisions.iter_mut().zip(other.decisions) {
            *total += count;
        }
        self.forced += other.forced;
        self.macro_paid += other.macro_paid;
        self.oracle_nodes += other.oracle_nodes;
        self.most_oracle_nodes = self.most_oracle_nodes.max(other.most_oracle_nodes);
        for (size, count) in other.tokens.buckets() {
            (0..count).for_each(|_| self.tokens.record(size));
        }
        for (size, count) in other.candidates.buckets() {
            (0..count).for_each(|_| self.candidates.record(size));
        }
        self.dropped_tokens += other.dropped_tokens;
        self.truncated_decisions += other.truncated_decisions;
        self.shard_bytes += other.shard_bytes;
        self.encoded_games += other.encoded_games;
    }
}

fn metadata(engine_commit: &str) -> ShardMetadata {
    ShardMetadata {
        engine_commit: engine_commit.to_owned(),
        macro_version: MACRO_VERSION,
        run_id: BENCH_RUN.to_owned(),
        actor_id: BENCH_ACTOR.to_owned(),
        mode: Mode::BehaviorCloning,
    }
}

fn shard_bytes(episodes: &[Episode], metadata: &ShardMetadata) -> Result<usize, ContractError> {
    let mut writer = ShardWriter::new(Vec::new(), metadata.clone())?;
    for episode in episodes {
        writer.write(episode)?;
    }
    Ok(writer.finish()?.len())
}

fn spec(cell: Matchup, seed: u64, bot: BotKind) -> GameSpec {
    let plan = SeatPlan {
        player: Player::Bot(bot),
        record: true,
    };
    GameSpec {
        matchup: cell,
        game_seed: seed,
        episode_id: episode_id(0, &[&seed.to_le_bytes()]),
        seats: [plan.clone(), plan],
        scenario: None,
    }
}

/// Plays one scripted game to its end, or until it fails. `None` when the
/// deadline came first.
fn play(
    spec: GameSpec,
    settings: &GameSettings,
    deadline: Instant,
) -> Result<Option<Game>, GameError> {
    let mut game = Game::new(spec, settings)?;
    game.advance_until(deadline)?;
    Ok(game.is_over().then_some(game))
}

fn run_thread(cell: Matchup, thread: u64, options: &BenchOptions) -> Result<Totals, ContractError> {
    let metadata = metadata(
        options
            .engine_commit
            .as_deref()
            .unwrap_or(ENGINE_COMMIT_UNKNOWN),
    );
    let empty = shard_bytes(&[], &metadata)?;
    let deadline = Instant::now() + Duration::from_secs_f64(options.seconds);
    let mut totals = Totals::default();
    let mut seed = options.first_seed + thread * SEEDS_PER_THREAD;
    while Instant::now() < deadline {
        let started = Instant::now();
        let game = play(spec(cell, seed, options.bot), &options.settings, deadline);
        seed += 1;
        let game = match game {
            Ok(Some(game)) => game,
            Ok(None) => {
                totals.cut_at_deadline += 1;
                continue;
            }
            Err(error) => {
                *totals.failures.entry(error.failure()).or_default() += 1;
                continue;
            }
        };
        let counts = game.env().counts();
        let finished = match game.finish() {
            Ok(finished) => finished,
            Err(abandoned) => {
                *totals.failures.entry(abandoned.failure).or_default() += 1;
                continue;
            }
        };
        totals.games += 1;
        totals.slowest_game_seconds = totals
            .slowest_game_seconds
            .max(started.elapsed().as_secs_f64());
        totals.turn_caps += u64::from(finished.outcome.turn_cap);
        for (total, count) in totals.decisions.iter_mut().zip(counts.policy) {
            *total += u64::from(count);
        }
        totals.forced += u64::from(counts.forced);
        totals.macro_paid += u64::from(counts.macro_paid);
        totals.oracle_nodes += counts.oracle_nodes;
        totals.most_oracle_nodes = totals.most_oracle_nodes.max(counts.most_oracle_nodes);
        if finished.episodes.is_empty() {
            continue;
        }
        for episode in &finished.episodes {
            for decision in episode.steps().decisions() {
                totals.tokens.record(decision.obs().tokens().len());
                let dropped = decision.obs().dropped_tokens();
                totals.dropped_tokens += u64::from(dropped);
                totals.truncated_decisions += u64::from(dropped > 0);
                totals.candidates.record(decision.obs().candidates().len());
            }
        }
        let bytes = shard_bytes(&finished.episodes, &metadata)?;
        totals.shard_bytes += u64::try_from(bytes.saturating_sub(empty)).unwrap_or(u64::MAX);
        totals.encoded_games += 1;
    }
    Ok(totals)
}

fn ratio(numerator: f64, denominator: f64) -> f64 {
    if denominator > 0.0 {
        numerator / denominator
    } else {
        0.0
    }
}

fn cell_report(cell: Matchup, totals: &Totals, options: &BenchOptions) -> CellReport {
    let games = totals.games as f64;
    let policy: u64 = totals.decisions.iter().sum();
    let all = (policy + totals.forced + totals.macro_paid) as f64;
    CellReport {
        cell: cell_label(cell),
        threads: options.threads,
        seconds: options.seconds,
        games: totals.games,
        games_per_second_per_core: ratio(games, options.seconds * options.threads as f64),
        decisions_per_seat: totals.decisions.map(|count| ratio(count as f64, games)),
        forced_share: ratio(totals.forced as f64, all),
        macro_share: ratio(totals.macro_paid as f64, all),
        oracle_nodes_per_game: ratio(totals.oracle_nodes as f64, games),
        most_oracle_nodes: totals.most_oracle_nodes,
        turn_caps: totals.turn_caps,
        games_cut_at_deadline: totals.cut_at_deadline,
        slowest_game_seconds: totals.slowest_game_seconds,
        failures: totals
            .failures
            .iter()
            .map(|(failure, count)| (format!("{failure:?}"), *count))
            .collect(),
        tokens: HistogramSummary::of(&totals.tokens),
        dropped_tokens: totals.dropped_tokens,
        truncated_decisions: totals.truncated_decisions,
        candidates: HistogramSummary::of(&totals.candidates),
        bytes_per_encoded_game: ratio(totals.shard_bytes as f64, totals.encoded_games as f64),
    }
}

/// Runs every cell in turn, each on `threads` threads at once.
pub fn bench(options: &BenchOptions) -> Result<BenchReport, ContractError> {
    let mut cells = vec![];
    for cell in &options.cells {
        let parts: Vec<Result<Totals, ContractError>> = thread::scope(|scope| {
            let handles: Vec<_> = (0..options.threads as u64)
                .map(|thread| scope.spawn(move || run_thread(*cell, thread, options)))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().expect("a bench thread panicked"))
                .collect()
        });
        let mut totals = Totals::default();
        for part in parts {
            totals.merge(part?);
        }
        cells.push(cell_report(*cell, &totals, options));
    }
    let seconds_per_game: Vec<f64> = cells
        .iter()
        .map(|cell| ratio(1.0, cell.games_per_second_per_core))
        .collect();
    let mean_seconds = ratio(seconds_per_game.iter().sum(), seconds_per_game.len() as f64);
    let seat_means: Vec<f64> = cells
        .iter()
        .flat_map(|cell| cell.decisions_per_seat)
        .collect();
    Ok(BenchReport {
        bot: Player::Bot(options.bot).to_string(),
        g_core: ratio(1.0, mean_seconds),
        d: ratio(seat_means.iter().sum(), seat_means.len() as f64),
        cells,
    })
}
