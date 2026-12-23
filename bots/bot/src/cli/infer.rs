//! `mtg-bot infer`: the gRPC inference service.

use std::env;
use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context};
use clap::{Args, ValueEnum};
use mtg_bot::infer::config::{
    defaults, BatchLimits, Device, InferConfig, ParityPolicy, PrivateAddr,
};
use mtg_bot::infer::fetch::FetchingSource;
use mtg_bot::infer::loader::{CheckpointSource, DirectorySource};
use mtg_bot::infer::memory::SessionMemory;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::infer::server::start;
use mtg_bot::store::S3Store;
use tokio::runtime::Builder;
use tokio::signal::ctrl_c;
use tokio::signal::unix::{signal, SignalKind};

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
pub struct InferArgs {
    /// The private address to listen on, such as the instance's private IPv4.
    #[arg(long)]
    bind: IpAddr,
    #[arg(long, default_value_t = defaults::PORT)]
    port: u16,
    /// The directory holding latest.json and the checkpoint directories.
    #[arg(long)]
    checkpoints: PathBuf,
    /// The run bucket. A checkpoint missing from `--checkpoints` is fetched
    /// from it.
    #[arg(long, env = "MTG_BOTS_BUCKET")]
    bucket: Option<String>,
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
    /// The GPU memory every session of the service may hold together, in
    /// MiB. It sets the arena limit of each session and how many padded
    /// row-tokens one model run holds. Without it, an arena has no limit.
    #[arg(long)]
    gpu_memory_mib: Option<usize>,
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
    fn memory(&self, resident: NonZeroUsize) -> anyhow::Result<Option<SessionMemory>> {
        match (self.device, self.gpu_memory_mib) {
            (_, None) => Ok(None),
            (DeviceArg::Cuda, Some(budget)) => Ok(Some(SessionMemory::split(budget, resident)?)),
            (DeviceArg::Cpu, Some(_)) => bail!("--gpu-memory-mib needs --device cuda"),
        }
    }

    pub(crate) fn config(&self) -> anyhow::Result<InferConfig> {
        let resident = positive(self.resident_sessions, "resident-sessions")?;
        let memory = self.memory(resident)?;
        let max_row_tokens = memory.map_or(BatchLimits::default().max_row_tokens, |memory| {
            memory.max_row_tokens
        });
        Ok(InferConfig {
            bind: PrivateAddr::new(SocketAddr::new(self.bind, self.port))?,
            checkpoints: self.checkpoints.clone(),
            device: match self.device {
                DeviceArg::Cpu => Device::Cpu,
                DeviceArg::Cuda => Device::Cuda {
                    device_id: self.cuda_device,
                    arena_bytes: memory.map(|memory| memory.arena_bytes),
                },
            },
            batch: BatchLimits {
                max_rows: positive(self.max_batch_rows, "max-batch-rows")?,
                max_wait: Duration::from_micros(self.max_batch_wait_us),
                max_row_tokens,
            },
            resident_sessions: resident,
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

/// The S3 client starts a separate runtime, and a runtime cannot start
/// inside another, so this runs before the service's runtime starts.
fn source(args: &InferArgs, config: &InferConfig) -> anyhow::Result<Arc<dyn CheckpointSource>> {
    let local = DirectorySource::new(
        &config.checkpoints,
        config.device,
        environment(args.onnxruntime.as_deref())?,
    );
    let Some(bucket) = &args.bucket else {
        return Ok(Arc::new(local));
    };
    let remote = S3Store::from_environment(bucket, None)?;
    Ok(Arc::new(FetchingSource::new(
        local,
        Box::new(remote),
        env::temp_dir(),
    )))
}

async fn serve(config: InferConfig, source: Arc<dyn CheckpointSource>) -> anyhow::Result<()> {
    let mut server = start(&config, source).await?;
    let mut terminate =
        signal(SignalKind::terminate()).context("cannot listen for the terminate signal")?;
    let failed = tokio::select! {
        interrupted = ctrl_c() => {
            interrupted.context("cannot listen for the interrupt signal")?;
            None
        }
        _ = terminate.recv() => None,
        error = server.failed() => Some(error),
    };
    server.shutdown().await?;
    failed.map_or(Ok(()), Err)
}

/// Runs the service on a multi-threaded runtime until SIGTERM or SIGINT.
pub fn run(args: InferArgs) -> anyhow::Result<()> {
    let config = args.config()?;
    let source = source(&args, &config)?;
    Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("cannot start the async runtime")?
        .block_on(serve(config, source))
}
