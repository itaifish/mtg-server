//! Operator commands that read a stage's database. `mtg-admin --help` lists
//! them.

use std::env;
use std::io;
use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

#[path = "../admin/mod.rs"]
mod admin;
#[path = "../db.rs"]
mod db;
#[path = "../store"]
mod store {
    pub mod saved_by;
}

const DEFAULT_LOG_FILTER: &str = "warn";

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER)),
        )
        .init();
    let args: Vec<String> = env::args().skip(1).collect();
    ExitCode::from(admin::run(&args, &mut io::stdout(), &mut io::stderr()).await)
}
