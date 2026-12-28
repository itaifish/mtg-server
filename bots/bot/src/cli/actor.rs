//! `mtg-bot actor`. On the actor hosts, `mtg-bots-container actor` starts
//! it as `mtg-bot actor --run-id <id> <actor_args>`, where `actor_args`
//! comes from the run parameter `/mtg-bots/exp1/run` that `bots/ops/run.py`
//! writes, and sets the `MTG_BOTS_*` variables each flag below falls back
//! to.

use std::io::stdout;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context};
use clap::{Args, ValueEnum};
use mtg_bot::actor::{defaults, Actor, ActorSettings};
use mtg_bot::catalog::{Catalog, FixedCatalog, StoreCatalog, DEFAULT_REFRESH};
use mtg_bot::clock::{Clock, SystemClock};
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::decks::{deck_named, experiment_cells, parse_cell};
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::infer::config::{defaults as infer_defaults, Device};
use mtg_bot::infer::loader::DirectorySource;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::policy::ort_local::LocalPolicy;
use mtg_bot::policy::remote::RemotePolicy;
use mtg_bot::policy::{NoNetwork, Policy};
use mtg_bot::reward::{defaults as reward_defaults, RewardError, RewardSettings};
use mtg_bot::scenario::draw::{DrawError, ScenarioDraw};
use mtg_bot::scenario::set::{lines, recipes};
use mtg_bot::schedule::{ActorMode, Schedule, PAST_SHARE};
use mtg_bot::served_catalog::ServedCatalog;
use mtg_bot::shard::{ShardLimits, ShardSink};
use mtg_bot::spot::{imds, stop_on_signals, watch_spot_notice, StopFlag};
use mtg_bot::store::{DirStore, ObjectStore, S3Store};
use mtg_bot::throttle::{defaults as throttle_defaults, StoreCursor, Throttle, ThrottleSettings};
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_engine::soak::Matchup;
use mtg_env::{EnvConfig, MACRO_VERSION};

/// The engine commit recorded in shard metadata, set at build time by the
/// image build.
const ENGINE_COMMIT: Option<&str> = option_env!("MTG_BOTS_ENGINE_COMMIT");
const UNKNOWN_COMMIT: &str = "unknown";

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PolicyArg {
    /// Checkpoint seats ask the inference service at `--endpoint`.
    Remote,
    /// Checkpoint seats run in this process on the CPU, from
    /// `--checkpoints`.
    Local,
    /// The purposeful bot plays both seats, for behavior cloning.
    Purposeful,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ModeArg {
    Selfplay,
    Probe,
}

#[derive(Args)]
pub struct ActorArgs {
    #[arg(long, env = "MTG_BOTS_RUN_ID")]
    run_id: String,
    #[arg(long, value_enum, default_value_t = PolicyArg::Remote)]
    policy: PolicyArg,
    /// What a remote or local policy plays. A purposeful actor always plays
    /// behavior-cloning games.
    #[arg(long, value_enum, default_value_t = ModeArg::Selfplay)]
    mode: ModeArg,
    #[arg(long, env = "MTG_BOTS_ACTOR_ID")]
    actor_id: String,
    /// The inference service, `<private ip>:50051`.
    #[arg(long, env = "MTG_BOTS_INFER_ENDPOINT")]
    endpoint: Option<String>,
    /// The run bucket. Without it, shards go under `--data-dir`.
    #[arg(long, env = "MTG_BOTS_BUCKET")]
    bucket: Option<String>,
    #[arg(long, env = "MTG_BOTS_DATA_DIR")]
    data_dir: Option<PathBuf>,
    /// The checkpoint root for `--policy local`.
    #[arg(long)]
    checkpoints: Option<PathBuf>,
    #[arg(long)]
    onnxruntime: Option<PathBuf>,
    #[arg(long, default_value_t = defaults::GAMES_IN_FLIGHT)]
    games_per_proc: usize,
    /// A seat-cell such as `ruby-storm/esper-goryos`, repeated. Without it
    /// the actor draws the four Experiment 1 cells uniformly.
    #[arg(long)]
    cell: Vec<String>,
    #[arg(long, default_value_t = PAST_SHARE)]
    past_share: f64,
    /// The deck a probe plays, such as `ruby-storm`.
    #[arg(long)]
    probe_deck: Option<String>,
    /// The frozen player a probe plays against, `checkpoint:<id>`.
    #[arg(long)]
    probe_opponent: Option<String>,
    #[arg(long, default_value_t = ShardLimits::default().max_episodes)]
    shard_episodes: usize,
    #[arg(long, default_value_t = ShardLimits::default().max_age.as_secs_f64())]
    shard_seconds: f64,
    #[arg(long, default_value_t = defaults::DRAIN.as_secs_f64())]
    drain_seconds: f64,
    #[arg(long, default_value_t = defaults::METRICS_INTERVAL.as_secs_f64())]
    metrics_seconds: f64,
    /// Stop after starting this many games.
    #[arg(long)]
    max_games: Option<u64>,
    /// The instance metadata service to poll for a Spot notice.
    #[arg(long, default_value = imds::HOST)]
    imds: String,
    #[arg(long)]
    no_imds: bool,
    #[arg(long, default_value_t = DEFAULT_MAX_STEPS)]
    search_steps: usize,
    /// Another S3 endpoint with path-style addressing, such as a local
    /// fake for tests.
    #[arg(long, hide = true)]
    s3_endpoint: Option<String>,
    /// Stop starting games while this actor's shards hold more than this
    /// many rows the learner has not read. At least the learner's
    /// `ppo.update_batch` divided by the number of actors. Without it the
    /// actor never waits for the learner.
    #[arg(long, env = "MTG_BOTS_MAX_UNREAD_ROWS")]
    max_unread_rows: Option<u64>,
    #[arg(long, default_value_t = throttle_defaults::POLL.as_secs_f64())]
    throttle_poll_seconds: f64,
    /// The rows a game in flight counts as against `--max-unread-rows` until
    /// this actor has finished a game.
    #[arg(long, default_value_t = throttle_defaults::EXPECTED_GAME_ROWS)]
    expected_game_rows: u64,
    /// The part of a win's reward that depends on how early the winner
    /// won. 0 scores every win the same.
    #[arg(long, default_value_t = reward_defaults::SPEED_BONUS)]
    speed_bonus: f32,
    /// The part of a win's reward that depends on the winner's life lead.
    #[arg(long, default_value_t = reward_defaults::LIFE_BONUS)]
    life_bonus: f32,
    /// The chance that a self-play game starts from a scenario of
    /// `bots/bot/scenarios`.
    #[arg(long, default_value_t = NO_SCENARIOS)]
    scenario_share: f64,
}

const NO_SCENARIOS: f64 = 0.0;

fn store(args: &ActorArgs) -> anyhow::Result<Box<dyn ObjectStore>> {
    match (&args.bucket, &args.data_dir) {
        (Some(bucket), _) => Ok(Box::new(S3Store::from_environment(
            bucket,
            args.s3_endpoint.as_deref(),
        )?)),
        (None, Some(dir)) => Ok(Box::new(DirStore::new(dir))),
        (None, None) => bail!("the actor needs --bucket or --data-dir"),
    }
}

pub(crate) fn mode(args: &ActorArgs) -> anyhow::Result<ActorMode> {
    Ok(match (args.policy, args.mode) {
        (PolicyArg::Purposeful, _) => ActorMode::BehaviorCloning,
        (_, ModeArg::Selfplay) => ActorMode::SelfPlay {
            past_share: args.past_share,
        },
        (_, ModeArg::Probe) => {
            let deck = args
                .probe_deck
                .as_deref()
                .context("a probe needs --probe-deck")?;
            let opponent = args
                .probe_opponent
                .as_deref()
                .context("a probe needs --probe-opponent")?;
            ActorMode::Probe {
                deck: deck_named(deck).with_context(|| format!("{deck} is not a deck"))?,
                opponent: opponent.parse()?,
            }
        }
    })
}

fn policy(args: &ActorArgs) -> anyhow::Result<Box<dyn Policy>> {
    Ok(match args.policy {
        PolicyArg::Purposeful => Box::new(NoNetwork),
        PolicyArg::Remote => Box::new(remote(args)?),
        PolicyArg::Local => {
            let root = args
                .checkpoints
                .as_deref()
                .context("--policy local needs --checkpoints")?;
            let source =
                DirectorySource::new(root, Device::Cpu, environment(args.onnxruntime.as_deref())?);
            Box::new(LocalPolicy::new(source))
        }
    })
}

pub(crate) fn cells(args: &ActorArgs) -> anyhow::Result<Vec<Matchup>> {
    if args.cell.is_empty() {
        return Ok(experiment_cells());
    }
    args.cell
        .iter()
        .map(|cell| parse_cell(cell).with_context(|| format!("{cell} is not a seat-cell")))
        .collect()
}

fn remote(args: &ActorArgs) -> anyhow::Result<RemotePolicy> {
    let endpoint = args
        .endpoint
        .as_deref()
        .context("--policy remote needs --endpoint or MTG_BOTS_INFER_ENDPOINT")?;
    Ok(RemotePolicy::connect(
        endpoint,
        infer_defaults::MAX_MESSAGE_BYTES,
    )?)
}

/// A behavior-cloning actor plays no checkpoint, so it reads no checkpoint
/// pointers from the store.
fn catalog(args: &ActorArgs, mode: &ActorMode) -> anyhow::Result<Box<dyn Catalog>> {
    if !mode.needs_checkpoint() {
        return Ok(Box::new(FixedCatalog::default()));
    }
    let store = StoreCatalog::new(store(args)?, &args.run_id, DEFAULT_REFRESH);
    if args.policy != PolicyArg::Remote {
        return Ok(Box::new(store));
    }
    Ok(Box::new(ServedCatalog::new(
        store,
        remote(args)?,
        DEFAULT_REFRESH,
    )))
}

fn throttle(args: &ActorArgs) -> anyhow::Result<Option<Throttle>> {
    let Some(max_unread_rows) = args.max_unread_rows else {
        return Ok(None);
    };
    let cursor = StoreCursor::new(store(args)?, &args.run_id, &args.actor_id);
    let settings = ThrottleSettings {
        max_unread_rows,
        poll: Duration::from_secs_f64(args.throttle_poll_seconds),
        expected_game_rows: args.expected_game_rows,
        prior_games: u64::try_from(args.games_per_proc)?,
    };
    Ok(Some(Throttle::new(settings, Box::new(cursor))))
}

pub(crate) fn reward(args: &ActorArgs) -> Result<RewardSettings, RewardError> {
    RewardSettings::new(args.speed_bonus, args.life_bonus)
}

/// The scenario games of the actor. An actor with no scenario share
/// reads no scenario.
pub(crate) fn scenarios(
    args: &ActorArgs,
    mode: &ActorMode,
    cells: &[Matchup],
) -> anyhow::Result<ScenarioDraw> {
    if args.scenario_share == NO_SCENARIOS {
        return Ok(ScenarioDraw::default());
    }
    if !matches!(mode, ActorMode::SelfPlay { .. }) {
        return Err(DrawError::Mode.into());
    }
    Ok(ScenarioDraw::new(
        args.scenario_share,
        lines()?,
        recipes()?,
        cells,
    )?)
}

pub fn run(args: ActorArgs) -> anyhow::Result<()> {
    let cells = cells(&args)?;
    let mode = mode(&args)?;
    let schedule = Schedule {
        run_id: args.run_id.clone(),
        actor_id: args.actor_id.clone(),
        scenarios: scenarios(&args, &mode, &cells)?,
        cells,
        mode,
    };
    let metadata = ShardMetadata {
        engine_commit: ENGINE_COMMIT.unwrap_or(UNKNOWN_COMMIT).to_owned(),
        macro_version: MACRO_VERSION,
        run_id: args.run_id.clone(),
        actor_id: args.actor_id.clone(),
        mode: schedule.mode.mode(),
    };
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let limits = ShardLimits {
        max_episodes: args.shard_episodes,
        max_age: Duration::from_secs_f64(args.shard_seconds),
    };
    let sink = ShardSink::new(metadata, store(&args)?, Box::new(SystemClock), limits);
    let catalog = catalog(&args, &schedule.mode)?;
    let stop = StopFlag::default();
    stop_on_signals(&stop).context("cannot listen for stop signals")?;
    if !args.no_imds {
        watch_spot_notice(&stop, args.imds.clone(), imds::POLL_INTERVAL);
    }
    let actor = Actor {
        schedule,
        settings: ActorSettings {
            games_in_flight: args.games_per_proc,
            game: GameSettings {
                env: EnvConfig::default(),
                search_steps: args.search_steps,
                encoder: GameEncoder::default(),
                reward: reward(&args)?,
            },
            drain: Duration::from_secs_f64(args.drain_seconds),
            metrics_interval: Duration::from_secs_f64(args.metrics_seconds),
            retry_wait: defaults::RETRY_WAIT,
            max_policy_failures: defaults::MAX_POLICY_FAILURES,
            advance_budget: defaults::ADVANCE_BUDGET,
            max_games: args.max_games,
        },
        policy: policy(&args)?,
        catalog,
        sink,
        clock,
        stop,
        metrics_out: Box::new(stdout()),
        throttle: throttle(&args)?,
    };
    let summary = actor.run()?;
    tracing::info!(
        "actor stopped: {} games started, {} finished, {} episodes in {} shards, {} cut off, failures {:?}",
        summary.games_started,
        summary.games_finished,
        summary.episodes,
        summary.shards,
        summary.cut_off,
        summary.failures
    );
    Ok(())
}

#[cfg(test)]
#[path = "actor_reward_test.rs"]
mod reward_test;
