//! The policy network on ONNX Runtime through the `ort` crate.

use std::collections::HashMap;
use std::env;
use std::fmt::Debug;
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process;

use mtg_bots_contract::collate::{CheckpointRows, Collated};
use mtg_bots_contract::constants::{onnx_input, onnx_output, CAND_NUM, CAND_REFS, F_CAT, F_NUM};
use mtg_bots_contract::stamp::Stamp;
use ort::environment::Environment;
use ort::ep::{ArenaExtendStrategy, CUDA};
use ort::session::builder::SessionBuilder;
use ort::session::{Session, SessionInputValue};
use ort::value::{Outlet, PrimitiveTensorElementType, TensorRef};

use crate::infer::config::Device;
use crate::infer::error::LoadError;
use crate::infer::model::{Model, ModelError, ModelOutput};
use crate::infer::placement::{self, describe, misplaced, off_provider, providers, PlacedNode};

const INPUTS: [&str; 9] = [
    onnx_input::TOKENS_CAT,
    onnx_input::TOKENS_NUM,
    onnx_input::TOKEN_MASK,
    onnx_input::CAND_KIND,
    onnx_input::CAND_CARD,
    onnx_input::CAND_PART,
    onnx_input::CAND_REF,
    onnx_input::CAND_NUM,
    onnx_input::CAND_MASK,
];
const OUTPUTS: [&str; 2] = [onnx_output::LOGITS, onnx_output::VALUE];

const ORT_ENVIRONMENT: &str = "mtg-bot-infer";
/// The environment variable with the path of the ONNX Runtime library.
pub const ORT_LIBRARY_VARIABLE: &str = "ORT_DYLIB_PATH";
const ORT_LIBRARY: &str = "libonnxruntime.so";
/// Microsoft's builds of ONNX Runtime collect usage telemetry unless the
/// environment turns it off. The actors and the game server send none.
const ORT_TELEMETRY: bool = false;
/// ONNX Runtime appends `_<timestamp>.json` to the profile path it is given.
const PROFILE_PREFIX: &str = "mtg-bot-placement";
/// The probe batch has one row with one token and one candidate. A
/// candidate kind of 0 is padding, so the probe uses 1.
const PROBE_CAND_KIND: i64 = 1;
/// ONNX Runtime runs float32 MatMul and Gemm on the CUDA device in TF32
/// unless the session turns it off. The `ort` docs say TF32 is off by
/// default, but ONNX Runtime 1.32 defaults `use_tf32` to true. TF32 keeps 10
/// mantissa bits of each input. With trained weights, logits reach about
/// 40, and TF32 moves the log-probabilities by up to 1.5e-2. That is far
/// outside the parity gate of 1e-4.
const CUDA_TF32: bool = false;

/// Loads ONNX Runtime from `library`, or from the path in `ORT_DYLIB_PATH`,
/// or from `libonnxruntime.so` on the library search path. ONNX Runtime
/// allows one environment per process, so every session shares this one.
pub fn environment(library: Option<&Path>) -> Result<Environment, LoadError> {
    let library = library.map_or_else(
        || {
            env::var_os(ORT_LIBRARY_VARIABLE)
                .map_or_else(|| PathBuf::from(ORT_LIBRARY), PathBuf::from)
        },
        Path::to_owned,
    );
    ort::init_from(&library)
        .map_err(|error| LoadError::Environment(error.to_string()))?
        .with_name(ORT_ENVIRONMENT)
        .with_telemetry(ORT_TELEMETRY)
        .build()
        .map_err(|error| LoadError::Environment(error.to_string()))
}

pub struct OrtModel {
    session: Session,
    /// The rows of the feature and part tables the checkpoint was trained
    /// with.
    rows: CheckpointRows,
}

fn runtime(path: &Path) -> impl Fn(String) -> LoadError + '_ {
    move |message| LoadError::Runtime {
        path: path.to_owned(),
        message,
    }
}

/// The arena grows in steps that double, up to `arena_bytes`, and then by
/// what is left. Fewer, larger regions leave less memory the arena cannot
/// join than one region per request would.
pub(crate) fn cuda(device_id: i32, arena_bytes: Option<NonZeroUsize>) -> CUDA {
    let provider = CUDA::default()
        .with_device_id(device_id)
        .with_tf32(CUDA_TF32)
        .with_arena_extend_strategy(ArenaExtendStrategy::NextPowerOfTwo);
    match arena_bytes {
        Some(limit) => provider.with_memory_limit(limit.get()),
        None => provider,
    }
}

/// CPU fallback stays on for the CUDA device, because ONNX Runtime places
/// shape arithmetic on the CPU by design and a session with fallback off
/// fails to load. `OrtModel::load` checks the placement instead.
fn builder(environment: &Environment, device: Device) -> Result<SessionBuilder, String> {
    let builder = Session::builder(environment).map_err(|error| error.to_string())?;
    match device {
        Device::Cpu => Ok(builder),
        Device::Cuda {
            device_id,
            arena_bytes,
        } => builder
            .with_execution_providers([cuda(device_id, arena_bytes).build().error_on_failure()])
            .map_err(|error| error.to_string()),
    }
}

fn probe() -> Collated {
    Collated {
        batch: 1,
        tokens: 1,
        candidates: 1,
        tokens_cat: vec![0; F_CAT],
        tokens_num: vec![0.0; F_NUM],
        token_mask: vec![true],
        cand_kind: vec![PROBE_CAND_KIND],
        cand_card: vec![0],
        cand_part: vec![0],
        cand_ref: vec![0; CAND_REFS],
        cand_num: vec![0.0; CAND_NUM],
        cand_mask: vec![true],
    }
}

/// Runs one probe batch through a profiled session of `path` on `device`
/// and returns the provider that ran each node.
pub fn placement(
    environment: &Environment,
    path: &Path,
    device: Device,
) -> Result<Vec<PlacedNode>, LoadError> {
    let profile_prefix = env::temp_dir().join(format!("{PROFILE_PREFIX}-{}", process::id()));
    let session = builder(environment, device)
        .and_then(|builder| {
            builder
                .with_profiling(&profile_prefix)
                .map_err(|error| error.to_string())
        })
        .and_then(|mut builder| {
            builder
                .commit_from_file(path)
                .map_err(|error| error.to_string())
        })
        .map_err(runtime(path))?;
    let rows = CheckpointRows { cards: 1, parts: 1 };
    let mut model = OrtModel { session, rows };
    let probed = model
        .run(&probe())
        .map_err(|error| runtime(path)(error.to_string()));
    let profile = model
        .session
        .end_profiling()
        .map_err(|error| runtime(path)(error.to_string()))?;
    let text = fs::read_to_string(&profile);
    fs::remove_file(&profile).map_err(|source| LoadError::Io {
        path: PathBuf::from(&profile),
        source,
    })?;
    probed?;
    let text = text.map_err(|source| LoadError::Io {
        path: PathBuf::from(&profile),
        source,
    })?;
    placement::read_profile(&text).map_err(|error| LoadError::Profile {
        path: PathBuf::from(&profile),
        message: error.to_string(),
    })
}

/// Fails when a node other than shape arithmetic runs off the GPU.
fn check_placement(
    environment: &Environment,
    path: &Path,
    device: Device,
) -> Result<(), LoadError> {
    let nodes = placement(environment, path, device)?;
    let off_gpu = off_provider(&nodes, providers::CUDA);
    tracing::info!(
        nodes = nodes.len(),
        off_gpu = off_gpu.len(),
        "{} runs these nodes off the GPU: {}",
        path.display(),
        describe(&off_gpu)
    );
    let wrong = misplaced(&nodes, providers::CUDA);
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(LoadError::Placement {
            path: path.to_owned(),
            nodes: describe(&wrong),
        })
    }
}

/// The network takes exactly the inputs `schema.json` lists, in that order,
/// and has every listed output. An extra input is a model input the
/// contract never fills, such as a deck id, so it fails the load.
pub(crate) fn check_names<'a>(
    inputs: impl IntoIterator<Item = &'a str>,
    outputs: impl IntoIterator<Item = &'a str>,
) -> Result<(), LoadError> {
    let found: Vec<&str> = inputs.into_iter().collect();
    if let Some(extra) = found.iter().find(|name| !INPUTS.contains(name)) {
        return Err(LoadError::ExtraInput((*extra).to_owned()));
    }
    if let Some(missing) = INPUTS.into_iter().find(|name| !found.contains(name)) {
        return Err(LoadError::MissingInput(missing));
    }
    if found != INPUTS {
        return Err(LoadError::InputOrder {
            expected: INPUTS.to_vec(),
            found: found.into_iter().map(str::to_owned).collect(),
        });
    }
    let outputs: Vec<&str> = outputs.into_iter().collect();
    match OUTPUTS.into_iter().find(|name| !outputs.contains(name)) {
        Some(name) => Err(LoadError::MissingOutput(name)),
        None => Ok(()),
    }
}

fn outlet_names(outlets: &[Outlet]) -> impl Iterator<Item = &str> {
    outlets.iter().map(Outlet::name)
}

fn read_stamp(session: &Session, path: &Path) -> Result<Stamp, LoadError> {
    let metadata = session
        .metadata()
        .map_err(|error| runtime(path)(error.to_string()))?;
    let props: HashMap<String, String> = metadata
        .custom_keys()
        .map_err(|error| runtime(path)(error.to_string()))?
        .into_iter()
        .filter_map(|key| metadata.custom(&key).map(|value| (key, value)))
        .collect();
    Ok(Stamp::read(|key| props.get(key).map(String::as_str))?)
}

impl OrtModel {
    /// Loads `policy.onnx` and returns the network with the compatibility
    /// stamp from its `metadata_props`. On the CUDA device the load fails
    /// when a node with floating-point data runs off the GPU.
    pub fn load(
        environment: &Environment,
        path: &Path,
        device: Device,
    ) -> Result<(Self, Stamp), LoadError> {
        Self::load_with(environment, path, device, Ok)
    }

    /// Loads like `load`, with `configure` applied to the session builder
    /// after the device's settings and before the network is read.
    pub fn load_with(
        environment: &Environment,
        path: &Path,
        device: Device,
        configure: impl FnOnce(SessionBuilder) -> Result<SessionBuilder, String>,
    ) -> Result<(Self, Stamp), LoadError> {
        if let Device::Cuda { .. } = device {
            check_placement(environment, path, device)?;
        }
        let session = builder(environment, device)
            .and_then(configure)
            .and_then(|mut builder| {
                builder
                    .commit_from_file(path)
                    .map_err(|error| error.to_string())
            })
            .map_err(runtime(path))?;
        check_names(
            outlet_names(session.inputs()),
            outlet_names(session.outputs()),
        )?;
        let stamp = read_stamp(&session, path)?;
        let rows = CheckpointRows {
            cards: stamp.card_features.rows,
            parts: stamp.card_parts.rows,
        };
        Ok((Self { session, rows }, stamp))
    }
}

fn runtime_error(error: ort::Error) -> ModelError {
    ModelError::Runtime(error.to_string())
}

fn input<'v, T: PrimitiveTensorElementType + Clone + Debug + 'static, const N: usize>(
    name: &'static str,
    shape: [usize; N],
    data: &'v [T],
) -> Result<(&'static str, SessionInputValue<'v>), ModelError> {
    let tensor = TensorRef::from_array_view((shape, data)).map_err(runtime_error)?;
    Ok((name, tensor.into()))
}

impl Model for OrtModel {
    fn run(&mut self, inputs: &Collated) -> Result<ModelOutput, ModelError> {
        let clamped = inputs.clamp(self.rows);
        let inputs = clamped.as_ref();
        let (b, t, c) = (inputs.batch, inputs.tokens, inputs.candidates);
        let values = vec![
            input(onnx_input::TOKENS_CAT, [b, t, F_CAT], &inputs.tokens_cat)?,
            input(onnx_input::TOKENS_NUM, [b, t, F_NUM], &inputs.tokens_num)?,
            input(onnx_input::TOKEN_MASK, [b, t], &inputs.token_mask)?,
            input(onnx_input::CAND_KIND, [b, c], &inputs.cand_kind)?,
            input(onnx_input::CAND_CARD, [b, c], &inputs.cand_card)?,
            input(onnx_input::CAND_PART, [b, c], &inputs.cand_part)?,
            input(onnx_input::CAND_REF, [b, c, CAND_REFS], &inputs.cand_ref)?,
            input(onnx_input::CAND_NUM, [b, c, CAND_NUM], &inputs.cand_num)?,
            input(onnx_input::CAND_MASK, [b, c], &inputs.cand_mask)?,
        ];
        let outputs = self.session.run(values).map_err(runtime_error)?;
        let extract = |name: &str| -> Result<Vec<f32>, ModelError> {
            let (_, data) = outputs[name]
                .try_extract_tensor::<f32>()
                .map_err(runtime_error)?;
            Ok(data.to_vec())
        };
        Ok(ModelOutput {
            logits: extract(onnx_output::LOGITS)?,
            values: extract(onnx_output::VALUE)?,
        })
    }
}
