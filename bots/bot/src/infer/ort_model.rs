//! The policy network on ONNX Runtime through the `ort` crate.

use std::collections::HashMap;
use std::env;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use mtg_bots_contract::collate::Collated;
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
    onnx_input::CAND_REF,
    onnx_input::CAND_NUM,
    onnx_input::CAND_MASK,
    onnx_input::DECK_ID,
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

fn check_names(session: &Session) -> Result<(), LoadError> {
    let has = |outlets: &[Outlet], name: &str| outlets.iter().any(|outlet| outlet.name() == name);
    let missing_input = INPUTS.into_iter().find(|name| !has(session.inputs(), name));
    let missing_output = OUTPUTS
        .into_iter()
        .find(|name| !has(session.outputs(), name));
    match (missing_input, missing_output) {
        (Some(name), _) => Err(LoadError::MissingInput(name)),
        (None, Some(name)) => Err(LoadError::MissingOutput(name)),
        (None, None) => Ok(()),
    }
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
        check_names(&session)?;
        let stamp = read_stamp(&session, path)?;
        Ok((Self { session }, stamp))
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
        let (b, t, c) = (inputs.batch, inputs.tokens, inputs.candidates);
        let values = vec![
            input(onnx_input::TOKENS_CAT, [b, t, F_CAT], &inputs.tokens_cat)?,
            input(onnx_input::TOKENS_NUM, [b, t, F_NUM], &inputs.tokens_num)?,
            input(onnx_input::TOKEN_MASK, [b, t], &inputs.token_mask)?,
            input(onnx_input::CAND_KIND, [b, c], &inputs.cand_kind)?,
            input(onnx_input::CAND_CARD, [b, c], &inputs.cand_card)?,
            input(onnx_input::CAND_REF, [b, c, CAND_REFS], &inputs.cand_ref)?,
            input(onnx_input::CAND_NUM, [b, c, CAND_NUM], &inputs.cand_num)?,
            input(onnx_input::CAND_MASK, [b, c], &inputs.cand_mask)?,
            input(onnx_input::DECK_ID, [b], &inputs.deck_id)?,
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
