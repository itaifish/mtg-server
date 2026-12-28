//! `mtg-bot eval --manifest eval/<eval-id>/manifest.json`.
//!
//! With `--endpoint`, the checkpoint seats ask the inference service, which
//! loads any checkpoint of its run by id. Without it they run the manifest's
//! checkpoints on this host's CPU.

use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::Args;
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::eval::manifest::Manifest;
use mtg_bot::eval::results::write_records;
use mtg_bot::eval::run::{run_eval, EvalOptions};
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::infer::config::{defaults as infer_defaults, Device};
use mtg_bot::infer::loader::DirectorySource;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::policy::ort_local::LocalPolicy;
use mtg_bot::policy::remote::RemotePolicy;
use mtg_bot::policy::{NoNetwork, Policy};
use mtg_bot::reward::RewardSettings;
use mtg_env::EnvConfig;
use serde_json::json;

/// Games played at once, so each network call scores a batch.
const GAMES_IN_FLIGHT: usize = 256;

#[derive(Args)]
pub struct EvalArgs {
    #[arg(long)]
    manifest: PathBuf,
    #[arg(long)]
    onnxruntime: Option<PathBuf>,
    #[arg(long, default_value_t = GAMES_IN_FLIGHT)]
    games_in_flight: usize,
    /// The inference service, as `host:port`.
    #[arg(long, env = "MTG_BOTS_INFER_ENDPOINT")]
    endpoint: Option<String>,
}

/// Where the checkpoint seats get their actions.
#[derive(Debug, PartialEq, Eq)]
enum PolicySource<'a> {
    Remote(&'a str),
    Local(&'a Path),
    NoCheckpoints,
}

fn policy_source<'a>(endpoint: Option<&'a str>, checkpoints: Option<&'a Path>) -> PolicySource<'a> {
    match (endpoint, checkpoints) {
        (Some(endpoint), _) => PolicySource::Remote(endpoint),
        (None, Some(root)) => PolicySource::Local(root),
        (None, None) => PolicySource::NoCheckpoints,
    }
}

pub fn run(args: EvalArgs) -> anyhow::Result<()> {
    let manifest = Manifest::read(&args.manifest)?;
    let source = policy_source(args.endpoint.as_deref(), manifest.checkpoints.as_deref());
    let mut policy: Box<dyn Policy> = match source {
        PolicySource::Remote(endpoint) => Box::new(RemotePolicy::connect(
            endpoint,
            infer_defaults::MAX_MESSAGE_BYTES,
        )?),
        PolicySource::Local(root) => Box::new(LocalPolicy::new(DirectorySource::new(
            root,
            Device::Cpu,
            environment(args.onnxruntime.as_deref())?,
        ))),
        PolicySource::NoCheckpoints => Box::new(NoNetwork),
    };
    let options = EvalOptions {
        games_in_flight: args.games_in_flight,
        settings: GameSettings {
            env: EnvConfig::default(),
            search_steps: DEFAULT_MAX_STEPS,
            encoder: GameEncoder::default(),
            reward: RewardSettings::default(),
        },
    };
    let records = run_eval(&manifest, &mut policy, &options)?;
    write_records(&manifest.output, &records)
        .with_context(|| format!("cannot write {}", manifest.output.display()))?;
    let faults: u32 = records
        .iter()
        .map(|record| record.oracle_faults + record.refusals)
        .sum();
    println!(
        "{}",
        json!({
            "eval_id": manifest.eval_id,
            "games": records.len(),
            "faulted_games": faults,
            "output": manifest.output.display().to_string(),
        })
    );
    Ok(())
}

#[cfg(test)]
#[path = "eval_source_test.rs"]
mod source_test;
