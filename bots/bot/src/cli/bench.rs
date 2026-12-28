//! `mtg-bot bench-env`: the Step 2 actor benchmark.

use std::fs;
use std::path::PathBuf;

use anyhow::Context;
use clap::Args;
use mtg_bot::bench_env::{bench, BenchOptions};
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::decks::{experiment_cells, parse_cell};
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::players::BotKind;
use mtg_bot::reward::RewardSettings;
use mtg_env::EnvConfig;

const ENGINE_COMMIT: Option<&str> = option_env!("MTG_BOTS_ENGINE_COMMIT");

#[derive(Args)]
pub struct BenchEnvArgs {
    /// Seconds per seat-cell.
    #[arg(long, default_value_t = 60.0)]
    seconds: f64,
    /// Game loops run at once, one per core.
    #[arg(long, default_value_t = 1)]
    threads: usize,
    /// `purposeful`, which encodes every decision through the cloning map,
    /// or `random`, which encodes nothing.
    #[arg(long, default_value = "purposeful")]
    bot: String,
    /// A seat-cell such as `ruby-storm/esper-goryos`, repeated. Without it
    /// the bench plays the four Experiment 1 cells.
    #[arg(long)]
    cell: Vec<String>,
    #[arg(long, default_value_t = 0)]
    first_seed: u64,
    #[arg(long, default_value_t = DEFAULT_MAX_STEPS)]
    search_steps: usize,
    /// Also write the report here.
    #[arg(long)]
    out: Option<PathBuf>,
}

pub fn run(args: BenchEnvArgs) -> anyhow::Result<()> {
    let cells = if args.cell.is_empty() {
        experiment_cells()
    } else {
        args.cell
            .iter()
            .map(|cell| parse_cell(cell).with_context(|| format!("{cell} is not a seat-cell")))
            .collect::<anyhow::Result<_>>()?
    };
    let options = BenchOptions {
        seconds: args.seconds,
        threads: args.threads,
        cells,
        bot: BotKind::named(&args.bot)
            .with_context(|| format!("{} is not a bot; use purposeful or random", args.bot))?,
        settings: GameSettings {
            env: EnvConfig::default(),
            search_steps: args.search_steps,
            encoder: GameEncoder::default(),
            reward: RewardSettings::default(),
        },
        first_seed: args.first_seed,
        engine_commit: ENGINE_COMMIT.map(str::to_owned),
    };
    let report = serde_json::to_string(&bench(&options)?)?;
    if let Some(out) = &args.out {
        fs::write(out, &report).with_context(|| format!("cannot write {}", out.display()))?;
    }
    println!("{report}");
    Ok(())
}
