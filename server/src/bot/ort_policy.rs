use std::path::Path;
use std::slice::from_ref;
use std::sync::{Arc, Mutex, PoisonError};

use mtg_bot::infer::config::Device;
use mtg_bot::infer::model::Model;
use mtg_bot::infer::ort_model::{environment, OrtModel};
use mtg_bot::infer::scoring::{score_row, RowSelection};
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use ort::environment::Environment;
use ort::session::builder::SessionBuilder;

use super::policy::{PolicyError, SeatPolicy};
use super::probe::probed;

/// `choose` runs one row, so the value of that row is the first of the batch.
const ROW: usize = 0;
/// A deployed task has one vCPU. Without a setting, ONNX Runtime starts a
/// worker thread for each physical core of the host, which can be many more
/// than the task's CPU quota allows to run.
const INTRA_OP_THREADS: usize = 1;
/// The session runs its nodes one after another by default, so this pool
/// stays unused. The setting keeps it at one thread if that default changes.
const INTER_OP_THREADS: usize = 1;

/// The trained policy's network, run in this process on the CPU through the
/// model loader and the sampling rule of the `mtg-bot` actors.
pub struct OrtSeatPolicy {
    /// A model runs one batch at a time. Every bot game on the server shares
    /// this one model, so the decisions of games that play at once wait for
    /// each other. A policy decision took 7 ms at the median in a local run.
    /// A deployed task has one vCPU, so a pool of models would not decide
    /// faster there.
    model: Mutex<OrtModel>,
    /// ONNX Runtime allows one environment per process, and the session
    /// needs it for as long as it runs.
    _environment: Environment,
}

impl OrtSeatPolicy {
    /// Loads `policy.onnx` from `path`. ONNX Runtime is loaded from
    /// `library`, or from the library that `ORT_DYLIB_PATH` names. The load
    /// fails when the network was exported for another encoder or other id
    /// tables than the ones this server was built with, and when the network
    /// cannot choose a candidate of the probe row.
    pub fn load(path: &Path, library: Option<&Path>) -> Result<Self, String> {
        let environment = environment(library).map_err(|error| error.to_string())?;
        let (model, stamp) = OrtModel::load_with(&environment, path, Device::Cpu, single_threaded)
            .map_err(|error| error.to_string())?;
        let tables = Tables::embedded();
        stamp
            .check(tables)
            .and_then(|()| stamp.serves(&Stamp::local(), tables))
            .map_err(|error| error.to_string())?;
        probed(Self {
            model: Mutex::new(model),
            _environment: environment,
        })
        .map_err(|error| error.to_string())
    }
}

fn single_threaded(builder: SessionBuilder) -> Result<SessionBuilder, String> {
    let builder = builder
        .with_intra_threads(INTRA_OP_THREADS)
        .map_err(|error| error.to_string())?;
    builder
        .with_inter_threads(INTER_OP_THREADS)
        .map_err(|error| error.to_string())
}

/// The loader a server built with the `trained-bot` feature uses.
pub fn load_policy(path: &Path) -> Result<Arc<dyn SeatPolicy>, String> {
    let policy: Arc<dyn SeatPolicy> = Arc::new(OrtSeatPolicy::load(path, None)?);
    Ok(policy)
}

impl SeatPolicy for OrtSeatPolicy {
    /// Samples from the network's distribution over the row's candidates,
    /// as the actors did in training and evaluation.
    fn choose(&self, row: &ObsRow, uniform: f64) -> Result<usize, PolicyError> {
        let failed = |message: String| PolicyError(message);
        let inputs = collate(from_ref(row));
        // A panic in one decision poisons the lock. `OrtModel::run` assigns
        // to no field of the model, so the next decision can use the model.
        let output = self
            .model
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .run(&inputs)
            .map_err(|error| failed(error.to_string()))?;
        output
            .check(&inputs)
            .map_err(|error| failed(error.to_string()))?;
        let logits = &output.logits[..row.candidates().len()];
        let act = score_row(logits, output.values[ROW], RowSelection::Sample(uniform))
            .map_err(|error| failed(error.to_string()))?;
        Ok(usize::from(act.action))
    }
}
