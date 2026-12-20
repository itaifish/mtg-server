//! The policy network on ONNX Runtime through the `ort` crate.

use std::collections::HashMap;
use std::env;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use mtg_bots_contract::collate::{CheckpointRows, Collated};
use mtg_bots_contract::constants::{onnx_input, onnx_output, CAND_NUM, CAND_REFS, F_CAT, F_NUM};
use mtg_bots_contract::stamp::Stamp;
use ort::environment::Environment;
use ort::ep::CUDA;
use ort::session::builder::SessionBuilder;
use ort::session::{Session, SessionInputValue};
use ort::value::{Outlet, PrimitiveTensorElementType, TensorRef};

use crate::infer::config::Device;
use crate::infer::error::LoadError;
use crate::infer::model::{Model, ModelError, ModelOutput};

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
const ORT_LIBRARY_VARIABLE: &str = "ORT_DYLIB_PATH";
const ORT_LIBRARY: &str = "libonnxruntime.so";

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

fn builder(environment: &Environment, device: Device) -> Result<SessionBuilder, String> {
    let builder = Session::builder(environment).map_err(|error| error.to_string())?;
    match device {
        Device::Cpu => Ok(builder),
        Device::Cuda { device_id } => builder
            .with_execution_providers([CUDA::default()
                .with_device_id(device_id)
                .build()
                .error_on_failure()])
            .and_then(SessionBuilder::with_disable_cpu_fallback)
            .map_err(|error| error.to_string()),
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
    /// stamp from its `metadata_props`.
    pub fn load(
        environment: &Environment,
        path: &Path,
        device: Device,
    ) -> Result<(Self, Stamp), LoadError> {
        let session = builder(environment, device)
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
