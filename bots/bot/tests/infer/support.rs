//! Shared test pieces: observation rows, a fake network and checkpoint
//! source, stamped copies of the fixture ONNX model, parity files and a
//! running server.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;

use arrow_array::{ArrayRef, Float32Array, ListArray, RecordBatch};
use arrow_buffer::OffsetBuffer;
use arrow_ipc::writer::StreamWriter;
use arrow_schema::DataType;
use mtg_bot::infer::config::{
    defaults, BatchLimits, Device, InferConfig, ParityPolicy, PrivateAddr,
};
use mtg_bot::infer::error::LoadError;
use mtg_bot::infer::loader::{
    earlier_of, files, CheckpointSource, DirectorySource, LatestPointer, LoadedCheckpoint,
};
use mtg_bot::infer::model::{Model, ModelError, ModelOutput};
use mtg_bot::infer::ort_model::{self, OrtModel};
use mtg_bot::infer::parity::{column, ParitySet};
use mtg_bot::infer::proto::policy_client::PolicyClient;
use mtg_bot::infer::proto::{row_result, ActRequest, ActResponse, RowAct};
use mtg_bot::infer::server::{start, RunningServer};
use mtg_bots_contract::batch::observations_to_batch;
use mtg_bots_contract::collate::{collate, Collated};
use mtg_bots_contract::constants::{cand_num_slot, cat_slot, CAND_NUM, F_CAT, F_NUM, NO_REF};
use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::observations::encode_observations;
use mtg_bots_contract::parts::PartId;
use mtg_bots_contract::schema::parity_schema;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token};
use mtg_bots_contract::vocab::{CandKind, TokenType, Vocabulary};
use ort::environment::Environment;
use prost::Message;
use tempfile::TempDir;
use tonic::transport::Channel;

pub const RUN_ID: &str = "test-run";
const FIXTURE_MODEL: &str = "fixtures/fake_policy.onnx";
const ORT_LIBRARY_VARIABLE: &str = "ORT_DYLIB_PATH";
const ORT_CACHE: &str =
    ".cache/mtg-bot/onnxruntime-cpu-1.32.0/onnxruntime/capi/libonnxruntime.so.1.32.0";
const ORT_SCRIPT: &str = "bots/bot/scripts/onnxruntime.sh";
/// How far apart two checkpoints' fake logits are, so a test can tell which
/// checkpoint served a row.
const VERSION_LOGIT_STEP: f32 = 0.5;
const FAKE_VALUE_SCALE: f32 = 0.01;
const SEED_MIX: u64 = 0x9e37_79b9_7f4a_7c15;
const SEED_BITS: u32 = 24;
const POLL: Duration = Duration::from_millis(10);
const EVENTUALLY_POLLS: usize = 500;
const NEVER: Duration = Duration::from_secs(3600);

pub fn checkpoint(update: u64) -> CheckpointId {
    CheckpointId::new(RUN_ID, update).expect("the run id is not empty")
}

fn mix(seed: u64, slot: u64) -> f32 {
    let bits = (seed ^ slot).wrapping_mul(SEED_MIX) >> (u64::BITS - SEED_BITS);
    bits as f32 / (1u64 << SEED_BITS) as f32
}

/// A valid observation row whose numbers come from `seed`.
pub fn row(seed: u64, tokens: usize, candidates: usize) -> ObsRow {
    let token = |position: usize| {
        let mut token = Token {
            cat: [0; F_CAT],
            num: [0.0; F_NUM],
        };
        let kind = if position == 0 {
            TokenType::Global
        } else {
            TokenType::Object
        };
        token.cat[cat_slot::TOKEN_TYPE] = i32::from(kind.code());
        token.cat[cat_slot::LINK] = NO_REF;
        token.cat[cat_slot::LINK_SECOND] = NO_REF;
        token.num[0] = mix(seed, position as u64);
        token
    };
    let candidate = |position: usize| {
        let mut num = [0.0; CAND_NUM];
        num[cand_num_slot::INDEX] = position as f32;
        num[cand_num_slot::MANA_VALUE] = mix(seed, (position + tokens) as u64);
        EncodedCandidate {
            kind: CandKind::Number,
            card: None,
            part: PartId::NONE,
            refs: [None, None],
            num,
        }
    };
    ObsRow::new(
        (0..tokens).map(token).collect(),
        (0..candidates).map(candidate).collect(),
    )
    .expect("the test row is valid")
}

/// What the fake network returns: logit `c` of row `b` is that candidate's
/// `mana_value` number plus `VERSION_LOGIT_STEP` per policy version times
/// its index, and the value is `FAKE_VALUE_SCALE` times the version.
pub fn fake_outputs(inputs: &Collated, version: u64) -> ModelOutput {
    let shift = version as f32 * VERSION_LOGIT_STEP;
    let logits = (0..inputs.batch * inputs.candidates)
        .map(|position| {
            let num = &inputs.cand_num[position * CAND_NUM..(position + 1) * CAND_NUM];
            num[cand_num_slot::MANA_VALUE] + shift * num[cand_num_slot::INDEX]
        })
        .collect();
    ModelOutput {
        logits,
        values: vec![version as f32 * FAKE_VALUE_SCALE; inputs.batch],
    }
}

#[derive(Default)]
pub struct Calls {
    pub batches: Mutex<Vec<usize>>,
    pub loads: AtomicUsize,
}

pub struct FakeModel {
    version: u64,
    delay: Duration,
    calls: Arc<Calls>,
    /// Rows whose global token names this card get a NaN logit.
    poison: Option<CardId>,
}

impl Model for FakeModel {
    fn run(&mut self, inputs: &Collated) -> Result<ModelOutput, ModelError> {
        self.calls
            .batches
            .lock()
            .expect("no test panics while holding the lock")
            .push(inputs.batch);
        thread::sleep(self.delay);
        let mut output = fake_outputs(inputs, self.version);
        if let Some(poison) = self.poison {
            for b in 0..inputs.batch {
                let global = b * inputs.tokens * F_CAT;
                if inputs.tokens_cat[global + cat_slot::CARD_ID] == i64::from(poison.0) {
                    output.logits[b * inputs.candidates] = f32::NAN;
                }
            }
        }
        Ok(output)
    }
}

#[derive(Clone)]
pub struct FakeCheckpoint {
    pub stamp: Stamp,
    pub parity: Option<ParitySet>,
    pub delay: Duration,
    /// How long `load` takes, as a network load and its checks do on the
    /// GPU.
    pub load_delay: Duration,
    pub poison: Option<CardId>,
}

impl Default for FakeCheckpoint {
    fn default() -> Self {
        Self {
            stamp: Stamp::local(),
            parity: None,
            delay: Duration::ZERO,
            load_delay: Duration::ZERO,
            poison: None,
        }
    }
}

/// A checkpoint source held in memory.
#[derive(Default)]
pub struct FakeSource {
    pub latest: Mutex<Option<CheckpointId>>,
    pub checkpoints: Mutex<HashMap<CheckpointId, FakeCheckpoint>>,
    pub calls: Arc<Calls>,
}

impl FakeSource {
    pub fn with(
        checkpoints: impl IntoIterator<Item = (u64, FakeCheckpoint)>,
        latest: Option<u64>,
    ) -> Arc<Self> {
        let source = Self::default();
        *source.checkpoints.lock().expect("unshared") = checkpoints
            .into_iter()
            .map(|(update, fake)| (checkpoint(update), fake))
            .collect();
        *source.latest.lock().expect("unshared") = latest.map(checkpoint);
        Arc::new(source)
    }

    pub fn point_at(&self, update: u64) {
        *self
            .latest
            .lock()
            .expect("no test panics while holding the lock") = Some(checkpoint(update));
    }
}

impl CheckpointSource for FakeSource {
    fn latest(&self) -> Result<Option<CheckpointId>, LoadError> {
        Ok(self
            .latest
            .lock()
            .expect("no test panics while holding the lock")
            .clone())
    }

    fn load(&self, id: &CheckpointId) -> Result<LoadedCheckpoint, LoadError> {
        self.calls.loads.fetch_add(1, Ordering::SeqCst);
        let fake = self
            .checkpoints
            .lock()
            .expect("no test panics while holding the lock")
            .get(id)
            .cloned()
            .ok_or_else(|| LoadError::NotFound(id.clone()))?;
        thread::sleep(fake.load_delay);
        Ok(LoadedCheckpoint {
            model: Box::new(FakeModel {
                version: id.policy_version(),
                delay: fake.delay,
                calls: self.calls.clone(),
                poison: fake.poison,
            }),
            stamp: fake.stamp,
            parity: fake.parity,
        })
    }

    fn earlier(&self, id: &CheckpointId) -> Result<Vec<CheckpointId>, LoadError> {
        let checkpoints = self
            .checkpoints
            .lock()
            .expect("no test panics while holding the lock");
        Ok(earlier_of(id, checkpoints.keys().cloned()))
    }
}

pub fn config(batch: BatchLimits, parity: ParityPolicy) -> InferConfig {
    InferConfig {
        bind: PrivateAddr::new(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
            .expect("loopback is private"),
        checkpoints: PathBuf::new(),
        device: Device::Cpu,
        batch,
        resident_sessions: NonZeroUsize::new(defaults::RESIDENT_SESSIONS)
            .expect("RESIDENT_SESSIONS is not zero"),
        poll_interval: NEVER,
        metrics_interval: NEVER,
        parity,
        max_message_bytes: defaults::MAX_MESSAGE_BYTES,
    }
}

pub fn limits(max_rows: usize, max_wait: Duration) -> BatchLimits {
    BatchLimits {
        max_rows: NonZeroUsize::new(max_rows).expect("a test batch holds rows"),
        max_wait,
        ..BatchLimits::default()
    }
}

pub async fn serve(
    config: &InferConfig,
    source: Arc<dyn CheckpointSource>,
) -> (RunningServer, PolicyClient<Channel>) {
    let server = start(config, source).await.expect("the server starts");
    let client = connect(server.local_addr()).await;
    (server, client)
}

pub async fn connect(addr: SocketAddr) -> PolicyClient<Channel> {
    PolicyClient::connect(format!("http://{addr}"))
        .await
        .expect("the client connects")
}

pub fn request(update: u64, rows: &[ObsRow], uniforms: Vec<f64>) -> ActRequest {
    ActRequest {
        checkpoint_id: checkpoint(update).to_string(),
        observations: encode_observations(rows).expect("the rows encode"),
        uniforms,
        greedy: false,
    }
}

pub fn acts(response: &ActResponse) -> Vec<RowAct> {
    response
        .results
        .iter()
        .map(|result| match &result.result {
            Some(row_result::Result::Act(act)) => *act,
            other => panic!("expected an action, got {other:?}"),
        })
        .collect()
}

/// Waits until `done` holds, for up to five seconds.
pub async fn eventually(mut done: impl FnMut() -> bool) {
    for _ in 0..EVENTUALLY_POLLS {
        if done() {
            return;
        }
        tokio::time::sleep(POLL).await;
    }
    panic!("the condition did not hold within five seconds");
}

/// The ONNX Runtime library the tests load.
pub fn onnxruntime() -> PathBuf {
    let path = env::var_os(ORT_LIBRARY_VARIABLE).map_or_else(
        || PathBuf::from(env::var_os("HOME").expect("HOME is set")).join(ORT_CACHE),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "no ONNX Runtime library at {}; run {ORT_SCRIPT} or set {ORT_LIBRARY_VARIABLE}",
        path.display()
    );
    path
}

static ENVIRONMENT: LazyLock<Environment> =
    LazyLock::new(|| ort_model::environment(Some(&onnxruntime())).expect("ONNX Runtime loads"));

pub fn environment() -> Environment {
    ENVIRONMENT.clone()
}

#[derive(Clone, PartialEq, Message)]
struct StringStringEntry {
    #[prost(string, tag = "1")]
    key: String,
    #[prost(string, tag = "2")]
    value: String,
}

/// Only the `metadata_props` field of an ONNX `ModelProto`.
#[derive(Clone, PartialEq, Message)]
struct ModelMetadata {
    #[prost(message, repeated, tag = "14")]
    metadata_props: Vec<StringStringEntry>,
}

/// The fixture model with `pairs` as `metadata_props`. Protobuf merges a
/// repeated field that appears again later in the message, so appending the
/// encoded field to the file adds the entries.
pub fn stamped_model(pairs: &[(&str, String)]) -> Vec<u8> {
    let mut bytes = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_MODEL))
        .expect("the fixture model is checked in");
    let metadata = ModelMetadata {
        metadata_props: pairs
            .iter()
            .map(|(key, value)| StringStringEntry {
                key: (*key).to_owned(),
                value: value.clone(),
            })
            .collect(),
    };
    bytes.extend(metadata.encode_to_vec());
    bytes
}

/// Writes `parity.arrow` with the parity schema.
pub fn write_parity(path: &Path, set: &ParitySet) {
    let schema = parity_schema();
    let observations = observations_to_batch(&set.rows).expect("the rows encode");
    let DataType::List(item) = schema
        .field_with_name(column::LOGITS)
        .expect("the parity schema has logits")
        .data_type()
        .clone()
    else {
        panic!("logits is a list column");
    };
    let flat: Vec<f32> = set.logits.iter().flatten().copied().collect();
    let logits = ListArray::new(
        item,
        OffsetBuffer::from_lengths(set.logits.iter().map(Vec::len)),
        Arc::new(Float32Array::from(flat)),
        None,
    );
    let mut columns: Vec<ArrayRef> = observations.columns().to_vec();
    columns.push(Arc::new(logits));
    columns.push(Arc::new(Float32Array::from(set.values.clone())));
    let batch =
        RecordBatch::try_new(schema.clone(), columns).expect("the parity batch matches its schema");
    let mut writer = StreamWriter::try_new(
        fs::File::create(path).expect("the parity file opens"),
        &schema,
    )
    .expect("the parity stream starts");
    writer.write(&batch).expect("the parity batch writes");
    writer.finish().expect("the parity stream ends");
}

/// The outputs of `model` on `rows`, as a parity set.
pub fn parity_set(model: &mut dyn Model, rows: Vec<ObsRow>) -> ParitySet {
    let inputs = collate(&rows);
    let output = model.run(&inputs).expect("the network runs");
    let logits = rows
        .iter()
        .enumerate()
        .map(|(b, row)| {
            let start = b * inputs.candidates;
            output.logits[start..start + row.candidates().len()].to_vec()
        })
        .collect();
    ParitySet {
        rows,
        logits,
        values: output.values,
    }
}

/// A checkpoint root on disk for `DirectorySource`.
pub struct CheckpointDir {
    pub root: TempDir,
}

impl CheckpointDir {
    pub fn new() -> Self {
        Self {
            root: tempfile::tempdir().expect("a temporary directory"),
        }
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    /// Writes a checkpoint with the fixture model stamped with `pairs`, and
    /// a parity file of the model's outputs on `parity_rows`, when given.
    pub fn add(
        &self,
        update: u64,
        pairs: &[(&str, String)],
        parity_rows: Option<Vec<ObsRow>>,
    ) -> PathBuf {
        let dir = self.path().join(checkpoint(update).to_string());
        fs::create_dir_all(&dir).expect("the checkpoint directory is created");
        let model_path = dir.join(files::MODEL);
        fs::write(&model_path, stamped_model(pairs)).expect("the model is written");
        if let Some(rows) = parity_rows {
            let (mut model, _) = OrtModel::load(&environment(), &model_path, Device::Cpu)
                .expect("the fixture loads");
            write_parity(&dir.join(files::PARITY), &parity_set(&mut model, rows));
        }
        dir
    }

    /// Points `latest.json` at a checkpoint, the way the learner does: it
    /// writes a temporary file and renames it over the pointer.
    pub fn point_at(&self, update: u64) {
        let pointer = LatestPointer {
            checkpoint_id: checkpoint(update).to_string(),
        };
        let temporary = self.path().join("latest.json.tmp");
        fs::write(
            &temporary,
            serde_json::to_vec(&pointer).expect("the pointer serializes"),
        )
        .expect("the pointer is written");
        fs::rename(&temporary, self.path().join(files::LATEST)).expect("the pointer is renamed");
    }

    pub fn source(&self) -> Arc<DirectorySource> {
        Arc::new(DirectorySource::new(
            self.path(),
            Device::Cpu,
            environment(),
        ))
    }
}
