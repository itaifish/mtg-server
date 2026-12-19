use std::io;
use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use clap::{Args, Parser, Subcommand, ValueEnum};
use mtg_bot::infer::config::{
    defaults, BatchLimits, Device, InferConfig, ParityPolicy, PrivateAddr,
};
use mtg_bot::infer::loader::DirectorySource;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::infer::server::start;
use tokio::signal::ctrl_c;
use tokio::signal::unix::{signal, SignalKind};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "mtg-bot", about = "The mtg-server bot tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve the policy network over gRPC.
    Infer(InferArgs),
}

#[derive(Clone, Copy, ValueEnum)]
enum DeviceArg {
    Cpu,
    Cuda,
}

#[derive(Clone, Copy, ValueEnum)]
enum ParityArg {
    Required,
    IfPresent,
}

#[derive(Args)]
struct InferArgs {
    /// The private address to listen on, such as the instance's private IPv4.
    #[arg(long)]
    bind: IpAddr,
    #[arg(long, default_value_t = defaults::PORT)]
    port: u16,
    /// The directory holding latest.json and the checkpoint directories.
    #[arg(long)]
    checkpoints: PathBuf,
    #[arg(long, value_enum, default_value_t = DeviceArg::Cuda)]
    device: DeviceArg,
    #[arg(long, default_value_t = defaults::CUDA_DEVICE)]
    cuda_device: i32,
    /// The ONNX Runtime shared library. Without it the service reads
    /// ORT_DYLIB_PATH, then looks for libonnxruntime.so.
    #[arg(long)]
    onnxruntime: Option<PathBuf>,
    #[arg(long, default_value_t = defaults::MAX_BATCH_ROWS)]
    max_batch_rows: usize,
    #[arg(long, default_value_t = defaults::MAX_BATCH_WAIT.as_micros() as u64)]
    max_batch_wait_us: u64,
    #[arg(long, default_value_t = defaults::RESIDENT_SESSIONS)]
    resident_sessions: usize,
    #[arg(long, default_value_t = defaults::POLL_INTERVAL.as_secs())]
    poll_seconds: u64,
    #[arg(long, default_value_t = defaults::METRICS_INTERVAL.as_secs())]
    metrics_seconds: u64,
    #[arg(long, value_enum, default_value_t = ParityArg::Required)]
    parity: ParityArg,
    #[arg(long, default_value_t = defaults::MAX_MESSAGE_BYTES)]
    max_message_bytes: usize,
}

fn positive(value: usize, flag: &str) -> anyhow::Result<NonZeroUsize> {
    NonZeroUsize::new(value).with_context(|| format!("--{flag} must be at least 1"))
}

impl InferArgs {
    fn config(&self) -> anyhow::Result<InferConfig> {
        Ok(InferConfig {
            bind: PrivateAddr::new(SocketAddr::new(self.bind, self.port))?,
            checkpoints: self.checkpoints.clone(),
            device: match self.device {
                DeviceArg::Cpu => Device::Cpu,
                DeviceArg::Cuda => Device::Cuda {
                    device_id: self.cuda_device,
                },
            },
            batch: BatchLimits {
                max_rows: positive(self.max_batch_rows, "max-batch-rows")?,
                max_wait: Duration::from_micros(self.max_batch_wait_us),
            },
            resident_sessions: positive(self.resident_sessions, "resident-sessions")?,
            poll_interval: Duration::from_secs(self.poll_seconds),
            metrics_interval: Duration::from_secs(self.metrics_seconds),
            parity: match self.parity {
                ParityArg::Required => ParityPolicy::Required,
                ParityArg::IfPresent => ParityPolicy::IfPresent,
            },
            max_message_bytes: self.max_message_bytes,
        })
    }
}

async fn infer(args: InferArgs) -> anyhow::Result<()> {
    let config = args.config()?;
    let source = Arc::new(DirectorySource::new(
        &config.checkpoints,
        config.device,
        environment(args.onnxruntime.as_deref())?,
    ));
    let server = start(&config, source).await?;
    let mut terminate =
        signal(SignalKind::terminate()).context("cannot listen for the terminate signal")?;
    tokio::select! {
        interrupted = ctrl_c() => interrupted.context("cannot listen for the interrupt signal")?,
        _ = terminate.recv() => {}
    }
    server.shutdown().await
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(io::stderr)
        .init();
    match Cli::parse().command {
        Command::Infer(args) => infer(args).await,
    }
}
