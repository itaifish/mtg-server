//! Shared test pieces: a fake inference service, a fake S3 endpoint, a fake
//! instance metadata service, short games and an actor built from them.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Result as IoResult, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;

use chrono::{TimeZone, Utc};
use mtg_bot::actor::{defaults, Actor, ActorSettings};
use mtg_bot::catalog::{Checkpoints, FixedCatalog};
use mtg_bot::clock::{Clock, FixedClock};
use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::decks::experiment_cells;
use mtg_bot::game::GameSettings;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::infer::ort_model::environment as ort_environment;
use mtg_bot::infer::proto::policy_server::{Policy as PolicyRpc, PolicyServer};
use mtg_bot::infer::proto::{
    row_result, ActRequest, ActResponse, Empty, RowAct, RowResult, Session, SessionList,
};
use mtg_bot::policy::Policy;
use mtg_bot::reward::RewardSettings;
use mtg_bot::scenario::draw::ScenarioDraw;
use mtg_bot::schedule::{ActorMode, Schedule};
use mtg_bot::shard::{ShardLimits, ShardSink};
use mtg_bot::spot::StopFlag;
use mtg_bot::store::{DirStore, ObjectStore};
use mtg_bots_contract::episode::{CheckpointId, Episode};
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::observations::decode_observations;
use mtg_bots_contract::shard::ShardReader;
use mtg_bots_contract::vocab::Mode;
use mtg_env::{EnvConfig, MACRO_VERSION};
use ort::environment::Environment;
use tokio::runtime::Builder;
use tonic::transport::server::TcpIncoming;
use tonic::transport::Server;
use tonic::{Request, Response, Status};

pub const RUN_ID: &str = "test-run";
pub const ACTOR_ID: &str = "actor-0";
pub const ENGINE_COMMIT: &str = "test-commit";
/// Games end at this turn, so a debug-build test game takes about a
/// second.
pub const SHORT_TURN_CAP: u32 = 3;
const LOOPBACK: &str = "127.0.0.1:0";
/// 2026-12-19 00:00 UTC, the clock every test actor reads.
const TEST_TIME: (i32, u32, u32) = (2026, 12, 19);
const ORT_LIBRARY_VARIABLE: &str = "ORT_DYLIB_PATH";
const ORT_CACHE: &str =
    ".cache/mtg-bot/onnxruntime-cpu-1.32.0/onnxruntime/capi/libonnxruntime.so.1.32.0";
const UV: &str = "uv";
/// A response body for a fake S3 put.
const ETAG: &str = "\"fake\"";
const HTTP_OK: &str = "200 OK";
const HTTP_NOT_FOUND: &str = "404 Not Found";
const NO_SUCH_KEY: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>NoSuchKey</Code><Message>none</Message></Error>";

pub fn checkpoint(update: u64) -> CheckpointId {
    CheckpointId::new(RUN_ID, update).expect("the run id is not empty")
}

pub fn clock() -> FixedClock {
    let (year, month, day) = TEST_TIME;
    FixedClock(
        Utc.with_ymd_and_hms(year, month, day, 0, 0, 0)
            .single()
            .expect("the test time is valid"),
    )
}

pub fn short_games() -> GameSettings {
    GameSettings {
        env: EnvConfig {
            turn_cap: SHORT_TURN_CAP,
            ..EnvConfig::default()
        },
        search_steps: DEFAULT_MAX_STEPS,
        encoder: GameEncoder::default(),
        reward: RewardSettings::default(),
    }
}

pub fn settings(games_in_flight: usize, max_games: u64) -> ActorSettings {
    ActorSettings {
        games_in_flight,
        game: short_games(),
        drain: Duration::from_secs(600),
        metrics_interval: Duration::from_secs(3600),
        retry_wait: Duration::from_millis(10),
        max_policy_failures: 3,
        advance_budget: defaults::ADVANCE_BUDGET,
        max_games: Some(max_games),
    }
}

pub fn metadata(mode: Mode) -> ShardMetadata {
    ShardMetadata {
        engine_commit: ENGINE_COMMIT.to_owned(),
        macro_version: MACRO_VERSION,
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        mode,
    }
}

/// A writer the test can read after the actor is gone.
#[derive(Clone, Default)]
pub struct SharedOutput(pub Arc<Mutex<Vec<u8>>>);

impl Write for SharedOutput {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        self.0
            .lock()
            .expect("not poisoned")
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> IoResult<()> {
        Ok(())
    }
}

/// An actor over `store`, with the test clock and a fixed catalog.
pub fn actor<P: Policy>(
    mode: ActorMode,
    policy: P,
    latest: Option<CheckpointId>,
    store: Box<dyn ObjectStore>,
    settings: ActorSettings,
    stop: StopFlag,
    output: SharedOutput,
) -> Actor<P, FixedCatalog> {
    let schedule = Schedule {
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        cells: experiment_cells(),
        mode: mode.clone(),
        scenarios: ScenarioDraw::default(),
    };
    let clock: Arc<dyn Clock> = Arc::new(clock());
    let limits = ShardLimits {
        max_episodes: 3,
        max_age: Duration::from_secs(3600),
    };
    Actor {
        sink: ShardSink::new(
            metadata(mode.mode()),
            store,
            Box::new(self::clock()),
            limits,
        ),
        schedule,
        settings,
        policy,
        catalog: FixedCatalog(Checkpoints {
            latest,
            past: vec![],
        }),
        clock,
        stop,
        metrics_out: Box::new(output),
        throttle: None,
    }
}

/// Every file under `root`, by path relative to it, sorted.
pub fn files(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = vec![];
    let mut stack = vec![root.to_owned()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .expect("the path is under the root")
                    .display()
                    .to_string();
                found.push((relative, fs::read(&path).expect("the file reads")));
            }
        }
    }
    found.sort();
    found
}

/// The episodes of every shard under `root`, read by the contract reader.
pub fn shard_episodes(root: &Path) -> Vec<(ShardMetadata, Vec<Episode>)> {
    files(root)
        .into_iter()
        .filter(|(path, _)| path.ends_with(".arrows"))
        .map(|(path, bytes)| {
            let reader = ShardReader::new(bytes.as_slice())
                .unwrap_or_else(|error| panic!("{path} opens: {error}"));
            let metadata = reader.metadata().clone();
            let episodes = reader
                .collect::<Result<Vec<_>, _>>()
                .unwrap_or_else(|error| panic!("{path} reads: {error}"));
            (metadata, episodes)
        })
        .collect()
}

pub fn dir_store(root: &Path) -> Box<dyn ObjectStore> {
    Box::new(DirStore::new(root))
}

/// A fake inference service: each row takes the candidate the row's
/// uniform falls in, as if every candidate were equally likely.
#[derive(Clone, Default)]
pub struct FakeService {
    pub calls: Arc<Mutex<Vec<(String, usize)>>>,
}

#[tonic::async_trait]
impl PolicyRpc for FakeService {
    async fn act(&self, request: Request<ActRequest>) -> Result<Response<ActResponse>, Status> {
        let request = request.into_inner();
        let rows = decode_observations(&request.observations, Tables::embedded())
            .map_err(|error| Status::invalid_argument(error.to_string()))?;
        self.calls
            .lock()
            .expect("not poisoned")
            .push((request.checkpoint_id.clone(), rows.len()));
        let results = rows
            .iter()
            .zip(&request.uniforms)
            .map(|(row, uniform)| {
                let count = row.candidates().len();
                let action = ((uniform * count as f64) as usize).min(count - 1);
                RowResult {
                    result: Some(row_result::Result::Act(RowAct {
                        action: u32::try_from(action).expect("few candidates"),
                        logp: -(count as f32).ln(),
                        value: 0.0,
                    })),
                }
            })
            .collect();
        let policy_version = request
            .checkpoint_id
            .parse::<CheckpointId>()
            .map_or(0, |id| id.policy_version());
        Ok(Response::new(ActResponse {
            results,
            policy_version,
        }))
    }

    async fn sessions(&self, _: Request<Empty>) -> Result<Response<SessionList>, Status> {
        Ok(Response::new(SessionList {
            sessions: vec![Session {
                checkpoint_id: checkpoint(1).to_string(),
                policy_version: 1,
            }],
        }))
    }
}

/// Starts `service` on a loopback port in a background thread.
pub fn serve(service: FakeService) -> SocketAddr {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("the runtime starts");
    let incoming = {
        let _entered = runtime.enter();
        TcpIncoming::bind(LOOPBACK.parse().expect("a socket address"))
            .expect("the fake service binds")
    };
    let addr = incoming.local_addr().expect("the listener has an address");
    thread::spawn(move || {
        runtime.block_on(
            Server::builder()
                .add_service(PolicyServer::new(service))
                .serve_with_incoming(incoming),
        )
    });
    addr
}

/// One request the fake S3 endpoint received.
#[derive(Debug, Clone)]
pub struct S3Request {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// A fake S3 endpoint over HTTP/1.1: a put stores the body, a get returns
/// it, and every request is recorded.
#[derive(Clone, Default)]
pub struct FakeS3 {
    pub requests: Arc<Mutex<Vec<S3Request>>>,
    pub objects: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

fn read_request(reader: &mut BufReader<TcpStream>) -> Option<S3Request> {
    let mut line = String::new();
    if reader.read_line(&mut line).ok()? == 0 {
        return None;
    }
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let mut headers = HashMap::new();
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':')?;
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
    }
    if headers
        .get("expect")
        .is_some_and(|value| value.eq_ignore_ascii_case("100-continue"))
    {
        reader
            .get_mut()
            .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .ok()?;
    }
    let length: usize = headers
        .get("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(S3Request {
        method,
        path,
        headers,
        body,
    })
}

impl FakeS3 {
    fn respond(&self, request: &S3Request) -> (String, Vec<(String, String)>, Vec<u8>) {
        let key = request
            .path
            .split('?')
            .next()
            .unwrap_or_default()
            .to_owned();
        let mut objects = self.objects.lock().expect("not poisoned");
        match request.method.as_str() {
            "PUT" => {
                objects.insert(key, request.body.clone());
                (
                    HTTP_OK.to_owned(),
                    vec![("ETag".to_owned(), ETAG.to_owned())],
                    vec![],
                )
            }
            _ => match objects.get(&key) {
                Some(body) => (HTTP_OK.to_owned(), vec![], body.clone()),
                None => (
                    HTTP_NOT_FOUND.to_owned(),
                    vec![("Content-Type".to_owned(), "application/xml".to_owned())],
                    NO_SUCH_KEY.as_bytes().to_vec(),
                ),
            },
        }
    }

    /// Starts the endpoint and returns its URL.
    pub fn start(&self) -> String {
        let listener = TcpListener::bind(LOOPBACK).expect("the fake S3 binds");
        let addr = listener.local_addr().expect("the listener has an address");
        let fake = self.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let fake = fake.clone();
                thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
                    while let Some(request) = read_request(&mut reader) {
                        let (status, headers, body) = fake.respond(&request);
                        fake.requests.lock().expect("not poisoned").push(request);
                        let mut stream = reader.get_ref();
                        let mut head =
                            format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
                        for (name, value) in headers {
                            head.push_str(&format!("{name}: {value}\r\n"));
                        }
                        head.push_str("\r\n");
                        if stream.write_all(head.as_bytes()).is_err()
                            || stream.write_all(&body).is_err()
                        {
                            return;
                        }
                    }
                });
            }
        });
        format!("http://{addr}")
    }
}

/// A fake instance metadata service that answers the token request and
/// then the Spot action path with `spot_status`.
pub fn fake_imds(spot_status: &'static str) -> String {
    let listener = TcpListener::bind(LOOPBACK).expect("the fake IMDS binds");
    let addr = listener.local_addr().expect("the listener has an address");
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().expect("the stream clones"));
            let Some(request) = read_request(&mut reader) else {
                continue;
            };
            let (status, body) = if request.method == "PUT" {
                (HTTP_OK, "token")
            } else {
                (spot_status, "{\"action\": \"terminate\"}")
            };
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ignored = reader.get_mut().write_all(response.as_bytes());
        }
    });
    addr.to_string()
}

/// The ONNX Runtime library the tests load.
pub fn onnxruntime() -> PathBuf {
    let path = env::var_os(ORT_LIBRARY_VARIABLE).map_or_else(
        || PathBuf::from(env::var_os("HOME").expect("HOME is set")).join(ORT_CACHE),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "no ONNX Runtime library at {}; run bots/bot/scripts/onnxruntime.sh or set {ORT_LIBRARY_VARIABLE}",
        path.display()
    );
    path
}

static ENVIRONMENT: LazyLock<Environment> =
    LazyLock::new(|| ort_environment(Some(&onnxruntime())).expect("ONNX Runtime loads"));

/// The process's ONNX Runtime environment. ONNX Runtime allows one.
pub fn environment() -> Environment {
    ENVIRONMENT.clone()
}

/// The repository root.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository root exists")
}

/// Runs a Python snippet in the `uv` project at `project` (relative to the
/// repository root) and returns its stdout.
pub fn python(project: &str, code: &str, args: &[&str]) -> String {
    let output = Command::new(UV)
        .args(["run", "--quiet", "--project"])
        .arg(repo_root().join(project))
        .args(["python", "-c", code])
        .args(args)
        .output()
        .expect("uv runs; install it to run this test");
    assert!(
        output.status.success(),
        "the Python check failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("the output is UTF-8")
}
