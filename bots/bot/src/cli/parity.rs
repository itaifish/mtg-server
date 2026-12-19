//! `mtg-bot parity --checkpoint <dir>`, which the learner runs before it
//! publishes a checkpoint. Exit code 0 passes.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use mtg_bot::infer::config::defaults;
use mtg_bot::infer::ort_model::environment;
use mtg_bot::parity_check::{check_checkpoint, DeviceRequest};

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DevicesArg {
    /// The CPU, and CUDA when the host has a device.
    Auto,
    Cpu,
    /// The CPU and CUDA, failing when CUDA cannot load.
    Cuda,
}

#[derive(Args)]
pub struct ParityArgs {
    #[arg(long)]
    checkpoint: PathBuf,
    /// A golden parity file to use instead of `<checkpoint>/golden.arrow`.
    #[arg(long)]
    golden: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = DevicesArg::Auto)]
    devices: DevicesArg,
    #[arg(long, default_value_t = defaults::CUDA_DEVICE)]
    cuda_device: i32,
    #[arg(long)]
    onnxruntime: Option<PathBuf>,
}

pub fn run(args: ParityArgs) -> anyhow::Result<ExitCode> {
    let device_id = args.cuda_device;
    let devices = match args.devices {
        DevicesArg::Auto => vec![
            DeviceRequest::Cpu,
            DeviceRequest::CudaIfAvailable { device_id },
        ],
        DevicesArg::Cpu => vec![DeviceRequest::Cpu],
        DevicesArg::Cuda => vec![DeviceRequest::Cpu, DeviceRequest::Cuda { device_id }],
    };
    let environment = environment(args.onnxruntime.as_deref())?;
    let summary = check_checkpoint(
        &environment,
        &args.checkpoint,
        args.golden.as_deref(),
        &devices,
    )?;
    println!("{}", serde_json::to_string(&summary)?);
    Ok(if summary.passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
