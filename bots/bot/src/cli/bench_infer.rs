//! `mtg-bot bench-infer --checkpoint <dir>`: the Step 2 inference
//! benchmark on one device.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use clap::{Args, ValueEnum};
use mtg_bot::bench_infer::{bench_model, InferBenchOptions, InferBenchReport};
use mtg_bot::infer::config::{defaults, Device};
use mtg_bot::infer::loader::files;
use mtg_bot::infer::ort_model::{environment, OrtModel};
use mtg_bot::infer::parity::read;

/// The spec's Step 2 batch sizes.
const DEFAULT_BATCHES: [usize; 3] = [64, 256, 1024];
const DEFAULT_SECONDS: f64 = 60.0;
const CPU_NAME: &str = "cpu";
const CUDA_NAME: &str = "cuda";

#[derive(Clone, Copy, ValueEnum)]
enum DeviceArg {
    Cpu,
    Cuda,
}

#[derive(Args)]
pub struct BenchInferArgs {
    /// A checkpoint directory with `policy.onnx` and `parity.arrow`. The
    /// batches repeat its parity rows.
    #[arg(long)]
    checkpoint: PathBuf,
    #[arg(long, value_enum, default_value_t = DeviceArg::Cuda)]
    device: DeviceArg,
    #[arg(long, default_value_t = defaults::CUDA_DEVICE)]
    cuda_device: i32,
    /// A batch size, repeated. Without it the bench runs 64, 256 and 1,024.
    #[arg(long)]
    batch: Vec<usize>,
    /// Seconds per batch size.
    #[arg(long, default_value_t = DEFAULT_SECONDS)]
    seconds: f64,
    #[arg(long)]
    onnxruntime: Option<PathBuf>,
    /// Also write the report here.
    #[arg(long)]
    out: Option<PathBuf>,
}

pub fn run(args: BenchInferArgs) -> anyhow::Result<()> {
    let (device, device_name) = match args.device {
        DeviceArg::Cpu => (Device::Cpu, CPU_NAME),
        DeviceArg::Cuda => (
            Device::Cuda {
                device_id: args.cuda_device,
                arena_bytes: None,
            },
            CUDA_NAME,
        ),
    };
    let environment = environment(args.onnxruntime.as_deref())?;
    let (mut model, _) = OrtModel::load(&environment, &args.checkpoint.join(files::MODEL), device)?;
    let parity = read(&args.checkpoint.join(files::PARITY))?;
    let options = InferBenchOptions {
        batches: if args.batch.is_empty() {
            DEFAULT_BATCHES.to_vec()
        } else {
            args.batch.clone()
        },
        per_batch: Duration::from_secs_f64(args.seconds),
    };
    let report = InferBenchReport {
        device: device_name.to_owned(),
        checkpoint: args.checkpoint.display().to_string(),
        rows: bench_model(&mut model, &parity.rows, &options)?,
    };
    let text = serde_json::to_string(&report)?;
    if let Some(out) = &args.out {
        fs::write(out, &text).with_context(|| format!("cannot write {}", out.display()))?;
    }
    println!("{text}");
    Ok(())
}
