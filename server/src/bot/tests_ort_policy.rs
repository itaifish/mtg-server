//! The bot's seat with a real network on ONNX Runtime. The network is the
//! parity fixture of `mtg-bot`, an exported policy with random weights. This
//! file is built only with the `trained-bot` feature, and its test needs the
//! ONNX Runtime library, like the tests of `mtg-bot`.

use std::env;
use std::path::PathBuf;

use mtg_bot::infer::ort_model::ORT_LIBRARY_VARIABLE;
use mtg_engine::game::state::GameStatus;
use mtg_engine::soak::Deck;

use super::ort_policy::OrtSeatPolicy;
use super::tests_support::{Counting, Table};

const FIXTURE_MODEL: &str = "../bots/bot/fixtures/parity/fixture-u00000001/policy.onnx";
/// The ONNX Runtime release the tests and the Docker image load.
const ORT_VERSION: &str = "1.32.0";
const ORT_SCRIPT: &str = "bots/bot/scripts/onnxruntime.sh";
const ORT_SCRIPT_TEXT: &str = include_str!("../../../bots/bot/scripts/onnxruntime.sh");
const DOCKERFILE_TEXT: &str = include_str!("../../../Dockerfile");
const HOME_VARIABLE: &str = "HOME";

/// Where `bots/bot/scripts/onnxruntime.sh` installs the CPU library, under
/// the home directory.
fn ort_cache() -> PathBuf {
    PathBuf::from(format!(
        ".cache/mtg-bot/onnxruntime-cpu-{ORT_VERSION}/onnxruntime/capi/libonnxruntime.so.{ORT_VERSION}"
    ))
}

/// The ONNX Runtime library the test loads, as the `mtg-bot` tests find it.
fn onnxruntime() -> PathBuf {
    let path = env::var_os(ORT_LIBRARY_VARIABLE).map_or_else(
        || PathBuf::from(env::var_os(HOME_VARIABLE).expect("HOME is set")).join(ort_cache()),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "no ONNX Runtime library at {}; run {ORT_SCRIPT} or set {ORT_LIBRARY_VARIABLE}",
        path.display()
    );
    path
}

#[test]
fn a_game_against_the_fixture_network_plays_to_its_end() {
    let model = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_MODEL);
    let policy = OrtSeatPolicy::load(&model, Some(&onnxruntime())).expect("the network loads");
    let policy = Counting::new(policy);
    let mut table = Table::new(Deck::EsperGoryos, Deck::RubyStorm);

    let finished = table.play(Some(&policy));

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert_eq!(table.state.status, GameStatus::Finished);
    assert!(table.tally.policy > 0, "{:?}", table.tally);
    assert!(policy.rows() >= table.tally.policy);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
    assert_eq!(table.tally.last_resort, 0, "{:?}", table.tally);
}

#[test]
fn the_install_script_and_the_docker_image_use_the_tested_release() {
    assert!(
        ORT_SCRIPT_TEXT.contains(&format!("\nVERSION={ORT_VERSION}\n")),
        "{ORT_SCRIPT} installs another release than {ORT_VERSION}"
    );
    assert!(
        DOCKERFILE_TEXT.contains(&format!("\nARG ONNXRUNTIME_VERSION={ORT_VERSION}\n")),
        "the Dockerfile installs another release than {ORT_VERSION}"
    );
}
