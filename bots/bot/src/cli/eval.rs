//! `mtg-bot eval --manifest eval/<eval-id>/manifest.json`.

use std::path::PathBuf;

use anyhow::Context;
use clap::Args;
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::eval::manifest::Manifest;
use mtg_bot::eval::results::write_records;
use mtg_bot::eval::run::{run_eval, EvalOptions};
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::infer::config::Device;
use mtg_bot::infer::loader::DirectorySource;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::policy::ort_local::LocalPolicy;
use mtg_bot::policy::{NoNetwork, Policy};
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
}

pub fn run(args: EvalArgs) -> anyhow::Result<()> {
    let manifest = Manifest::read(&args.manifest)?;
    let mut policy: Box<dyn Policy> = match &manifest.checkpoints {
        Some(root) => Box::new(LocalPolicy::new(DirectorySource::new(
            root,
            Device::Cpu,
            environment(args.onnxruntime.as_deref())?,
        ))),
        None => Box::new(NoNetwork),
    };
    let options = EvalOptions {
        games_in_flight: args.games_in_flight,
        settings: GameSettings {
            env: EnvConfig::default(),
            search_steps: DEFAULT_MAX_STEPS,
            encoder: GameEncoder::default(),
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
