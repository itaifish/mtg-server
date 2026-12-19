//! The parity gate on a random-weight PolicyNet that the learner exported
//! (`scripts/make_parity_fixture.py`): it passes the network the PyTorch
//! outputs came from, and fails the same network with one value-head bias
//! moved by 1e-2.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use mtg_bot::golden::{golden_bytes, golden_rows};
use mtg_bot::infer::loader::files;
use mtg_bot::infer::ort_model::environment as ort_environment;
use mtg_bot::parity_check::{check_checkpoint, DeviceRequest, GOLDEN};
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::observations::decode_observations;
use ort::environment::Environment;
use tempfile::TempDir;

const FIXTURE: &str = "fixtures/parity/fixture-u00000001";
const PERTURBED: &str = "policy_perturbed.onnx";
const GOLDEN_SET: &str = "fixtures/parity/v2/golden.arrow";
const GOLDEN_FIXTURE_ROWS: usize = 128;
const ORT_LIBRARY_VARIABLE: &str = "ORT_DYLIB_PATH";
const ORT_CACHE: &str =
    ".cache/mtg-bot/onnxruntime-cpu-1.32.0/onnxruntime/capi/libonnxruntime.so.1.32.0";
const DEVICES: [DeviceRequest; 2] = [
    DeviceRequest::Cpu,
    DeviceRequest::CudaIfAvailable { device_id: 0 },
];

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE)
}

fn onnxruntime() -> PathBuf {
    let path = env::var_os(ORT_LIBRARY_VARIABLE).map_or_else(
        || PathBuf::from(env::var_os("HOME").expect("HOME is set")).join(ORT_CACHE),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "no ONNX Runtime library at {}; run bots/bot/scripts/onnxruntime.sh",
        path.display()
    );
    path
}

static ENVIRONMENT: LazyLock<Environment> =
    LazyLock::new(|| ort_environment(Some(&onnxruntime())).expect("ONNX Runtime loads"));

/// A copy of the fixture whose `policy.onnx` is the perturbed network.
fn perturbed() -> TempDir {
    let dir = TempDir::new().expect("a temporary directory");
    for name in [files::PARITY, GOLDEN] {
        fs::copy(fixture().join(name), dir.path().join(name)).expect("the fixture copies");
    }
    fs::copy(fixture().join(PERTURBED), dir.path().join(files::MODEL))
        .expect("the perturbed network copies");
    dir
}

#[test]
fn the_exported_network_passes_its_pytorch_outputs_on_the_cpu() {
    let environment = ENVIRONMENT.clone();
    let summary =
        check_checkpoint(&environment, &fixture(), None, &DEVICES).expect("the gate runs");
    assert!(summary.passed, "{summary:?}");
    let cpu: Vec<_> = summary
        .results
        .iter()
        .filter(|result| result.device == "cpu")
        .collect();
    assert_eq!(
        cpu.len(),
        2,
        "parity.arrow and golden.arrow both ran: {summary:?}"
    );
    assert_eq!(cpu[1].rows, GOLDEN_FIXTURE_ROWS);
}

#[test]
fn one_weight_moved_by_a_hundredth_fails_the_gate() {
    let environment = ENVIRONMENT.clone();
    let dir = perturbed();
    let summary =
        check_checkpoint(&environment, dir.path(), None, &DEVICES).expect("the gate runs");
    assert!(!summary.passed, "{summary:?}");
    assert!(summary
        .results
        .iter()
        .all(|result| result.failures == result.rows));
}

#[test]
fn the_binary_exits_zero_on_a_pass_and_nonzero_on_a_failure() {
    let run = |dir: &Path| {
        Command::new(env!("CARGO_BIN_EXE_mtg-bot"))
            .arg("parity")
            .arg("--checkpoint")
            .arg(dir)
            .arg("--onnxruntime")
            .arg(onnxruntime())
            .output()
            .expect("mtg-bot runs")
    };
    let passed = run(&fixture());
    assert!(
        passed.status.success(),
        "{}",
        String::from_utf8_lossy(&passed.stderr)
    );
    let summary: serde_json::Value =
        serde_json::from_slice(&passed.stdout).expect("the summary is JSON");
    assert_eq!(summary["passed"], true);
    let dir = perturbed();
    assert!(!run(dir.path()).status.success());
}

#[test]
fn a_checkpoint_without_parity_rows_is_an_error() {
    let environment = ENVIRONMENT.clone();
    let dir = TempDir::new().expect("a temporary directory");
    fs::copy(fixture().join(files::MODEL), dir.path().join(files::MODEL)).expect("copies");
    assert!(check_checkpoint(&environment, dir.path(), None, &DEVICES).is_err());
}

#[test]
fn the_committed_golden_set_is_what_the_generator_writes() {
    let committed =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN_SET)).expect("committed");
    let rows = decode_observations(&committed, Tables::embedded()).expect("the set decodes");
    assert_eq!(rows.len(), GOLDEN_FIXTURE_ROWS);
    let (generated, summary) = golden_rows(GOLDEN_FIXTURE_ROWS, 0).expect("the generator runs");
    assert_eq!(generated, rows);
    assert!(summary.kinds.len() > 1, "{summary:?}");
    assert_eq!(golden_bytes(&generated).expect("encodes"), committed);
}
