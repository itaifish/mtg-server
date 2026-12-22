mod cli;

use std::io::stderr;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

use crate::cli::actor::ActorArgs;
use crate::cli::bench::BenchEnvArgs;
use crate::cli::bench_infer::BenchInferArgs;
use crate::cli::eval::EvalArgs;
use crate::cli::golden::GoldenArgs;
use crate::cli::infer::InferArgs;
use crate::cli::parity::ParityArgs;

#[derive(Parser)]
#[command(name = "mtg-bot", about = "The mtg-server bot tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Play games and write their episodes to trajectory shards.
    Actor(Box<ActorArgs>),
    /// Play scripted games of each seat-cell and report the Step 2 numbers.
    BenchEnv(BenchEnvArgs),
    /// Time a checkpoint's network at several batch sizes for Step 2.
    BenchInfer(BenchInferArgs),
    /// Play an evaluation manifest's paired bundles and write the results.
    Eval(EvalArgs),
    /// Check a checkpoint's ONNX network against its PyTorch outputs.
    Parity(ParityArgs),
    /// Write the parity golden observations.
    Golden(GoldenArgs),
    /// Serve the policy network over gRPC.
    Infer(InferArgs),
}

fn main() -> anyhow::Result<ExitCode> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(stderr)
        .init();
    match Cli::parse().command {
        Command::Actor(args) => cli::actor::run(*args).map(|()| ExitCode::SUCCESS),
        Command::BenchEnv(args) => cli::bench::run(args).map(|()| ExitCode::SUCCESS),
        Command::BenchInfer(args) => cli::bench_infer::run(args).map(|()| ExitCode::SUCCESS),
        Command::Eval(args) => cli::eval::run(args).map(|()| ExitCode::SUCCESS),
        Command::Parity(args) => cli::parity::run(args),
        Command::Golden(args) => cli::golden::run(args).map(|()| ExitCode::SUCCESS),
        Command::Infer(args) => cli::infer::run(args).map(|()| ExitCode::SUCCESS),
    }
}

#[cfg(test)]
#[path = "host_argv_test.rs"]
mod host_argv_test;
