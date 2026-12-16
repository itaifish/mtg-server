//! Operator commands that read a stage's database. `mtg-admin --help` lists
//! them.

// This binary compiles the engine of the server and uses only what a replay
// needs, so most of the engine and some of its re-exports are unused here.
// `store::replay` expects to be unused, which holds in the server and not
// here.
#![allow(dead_code, unused_imports, unfulfilled_lint_expectations)]

use std::env;
use std::io;
use std::process::ExitCode;

use tracing_subscriber::EnvFilter;

#[path = "../admin/mod.rs"]
mod admin;
#[path = "../cards/mod.rs"]
mod cards;
#[path = "../db.rs"]
mod db;
#[path = "../deck/mod.rs"]
mod deck;
#[path = "../engine/mod.rs"]
mod engine;
#[path = "../game/mod.rs"]
mod game;
#[path = "../store"]
mod store {
    pub mod action;
    pub mod replay;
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
