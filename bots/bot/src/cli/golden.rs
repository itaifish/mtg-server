//! `mtg-bot golden --out <file>`: writes the parity golden observations.

use std::path::PathBuf;

use clap::Args;
use mtg_bot::golden::{golden_rows, write_golden, GOLDEN_ROWS};

#[derive(Args)]
pub struct GoldenArgs {
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = GOLDEN_ROWS)]
    rows: usize,
    #[arg(long, default_value_t = 0)]
    first_seed: u64,
}

pub fn run(args: GoldenArgs) -> anyhow::Result<()> {
    let (rows, summary) = golden_rows(args.rows, args.first_seed)?;
    write_golden(&args.out, &rows)?;
    println!("{}", serde_json::to_string(&summary)?);
    Ok(())
}
