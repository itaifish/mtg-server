use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use super::availability::{BotOpponent, LoadPolicy, Unavailable};
use super::policy::SeatPolicy;
use super::tests_support::RowHashPolicy;

/// A file that exists. The stub loaders never read it.
const MODEL_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
const MISSING_MODEL_PATH: &str = "/models/secret-run/policy.onnx";
const LOAD_ERROR: &str = "cannot read /models/secret-run/policy.onnx";

fn loads(_path: &Path) -> Result<Arc<dyn SeatPolicy>, String> {
    let policy: Arc<dyn SeatPolicy> = Arc::new(RowHashPolicy);
    Ok(policy)
}

fn fails(_path: &Path) -> Result<Arc<dyn SeatPolicy>, String> {
    Err(LOAD_ERROR.into())
}

/// Reads the file first, as the ONNX Runtime loader does.
fn reads(path: &Path) -> Result<Arc<dyn SeatPolicy>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    loads(path)
}

const LOADS: Option<LoadPolicy> = Some(loads);
const FAILS: Option<LoadPolicy> = Some(fails);
const READS: Option<LoadPolicy> = Some(reads);

#[test]
fn a_server_built_without_the_trained_bot_offers_none() {
    let offered = BotOpponent::configured(Some(MODEL_PATH), None);

    assert_eq!(offered.unavailable(), Some(Unavailable::NotBuilt));
}

#[test]
fn a_server_with_no_model_path_offers_none() {
    for path in [None, Some(""), Some("  ")] {
        let offered = BotOpponent::configured(path, LOADS);

        assert_eq!(offered.unavailable(), Some(Unavailable::NotConfigured));
    }
}

#[test]
fn a_model_path_with_no_file_offers_none_and_keeps_the_path_from_clients() {
    let offered = BotOpponent::configured(Some(MISSING_MODEL_PATH), READS);

    let why = offered.unavailable().expect("no bot is offered");
    assert_eq!(why, Unavailable::LoadFailed);
    assert!(
        !why.reason().contains(MISSING_MODEL_PATH),
        "{}",
        why.reason()
    );
}

#[test]
fn a_model_that_does_not_load_offers_none_and_keeps_the_cause_from_clients() {
    let offered = BotOpponent::configured(Some(MODEL_PATH), FAILS);

    let why = offered.unavailable().expect("no bot is offered");
    assert_eq!(why, Unavailable::LoadFailed);
    assert!(!why.reason().contains(MODEL_PATH), "{}", why.reason());
}

#[test]
fn a_model_that_loads_is_offered() {
    let offered = BotOpponent::configured(Some(MODEL_PATH), LOADS);

    assert_eq!(offered.unavailable(), None);
}

#[test]
fn every_reason_is_a_sentence_for_the_lobby() {
    let reasons = [
        Unavailable::NotBuilt,
        Unavailable::NotConfigured,
        Unavailable::LoadFailed,
    ]
    .map(Unavailable::reason);

    for reason in reasons {
        assert!(reason.ends_with('.'), "{reason}");
    }
    let distinct: HashSet<&str> = reasons.into_iter().collect();
    assert_eq!(distinct.len(), reasons.len());
}

#[test]
fn the_trained_decks_are_the_two_presets_of_experiment_one() {
    assert_eq!(
        BotOpponent::trained_deck_ids(),
        ["ruby-storm", "esper-goryos"]
    );
}
