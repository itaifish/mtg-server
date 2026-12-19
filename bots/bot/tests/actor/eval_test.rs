use std::fs;
use std::path::{Path, PathBuf};

use mtg_bot::eval::manifest::Manifest;
use mtg_bot::eval::results::write_records;
use mtg_bot::eval::run::{bundle_seed, run_eval, EvalOptions};
use mtg_bot::infer::config::Device;
use mtg_bot::infer::loader::DirectorySource;
use mtg_bot::policy::ort_local::LocalPolicy;
use mtg_engine::soak::{Deck, Matchup};
use serde_json::json;
use tempfile::TempDir;

use crate::support::{environment, python, repo_root, short_games};

const EVAL_ID: &str = "test-eval";
const PILOT: &str = "checkpoint:fixture-u00000001";
const BASELINE: &str = "bot:random@1";
const BUNDLES: u32 = 2;
const CELLS: [&str; 2] = ["ruby-storm/esper-goryos", "esper-goryos/ruby-storm"];
const GAMES_IN_FLIGHT: usize = 8;

/// Reads the result file with `mtg_eval`, which rejects any other schema,
/// computes the uplift of the pilot over the baseline, and prints the
/// game count.
const PYTHON_CHECK: &str = r#"
import sys
from pathlib import Path
from mtg_eval.records import read_records
from mtg_eval.uplift import uplift
records = read_records([Path(sys.argv[1])])
assert all(record.eval_id == "test-eval" for record in records)
list(uplift(records, sys.argv[2], sys.argv[3]))
print(len(records))
"#;

fn write_manifest(dir: &Path) -> PathBuf {
    let checkpoints = repo_root().join("bots/bot/fixtures/parity");
    let manifest = json!({
        "eval_id": EVAL_ID,
        "cells": CELLS,
        "bundles": BUNDLES,
        "pairings": [
            {"play": PILOT, "draw": PILOT},
            {"play": BASELINE, "draw": PILOT},
            {"play": PILOT, "draw": BASELINE},
        ],
        "checkpoints": checkpoints,
        "choice": "sample",
        "output": "results.parquet",
    });
    let path = dir.join("manifest.json");
    fs::write(&path, manifest.to_string()).expect("the manifest writes");
    path
}

fn evaluate(dir: &Path) -> Vec<u8> {
    let manifest = Manifest::read(&write_manifest(dir)).expect("the manifest reads");
    let source = DirectorySource::new(
        manifest
            .checkpoints
            .clone()
            .expect("the manifest names checkpoints"),
        Device::Cpu,
        environment(),
    );
    let mut policy = LocalPolicy::new(source);
    let options = EvalOptions {
        games_in_flight: GAMES_IN_FLIGHT,
        settings: short_games(),
    };
    let records = run_eval(&manifest, &mut policy, &options).expect("the evaluation runs");
    assert_eq!(records.len(), CELLS.len() * BUNDLES as usize * 3);
    let first = Matchup {
        first: Deck::RubyStorm,
        second: Deck::EsperGoryos,
    };
    assert!(records[..3]
        .iter()
        .all(|record| record.game_seed == bundle_seed(EVAL_ID, first, 0)));
    write_records(&manifest.output, &records).expect("the results write");
    fs::read(&manifest.output).expect("the results read")
}

#[test]
fn an_evaluation_writes_results_mtg_eval_accepts_and_a_rerun_writes_the_same_bytes() {
    let first = TempDir::new().expect("a temporary directory");
    let second = TempDir::new().expect("a temporary directory");
    let bytes = evaluate(first.path());
    assert_eq!(bytes, evaluate(second.path()));
    let results = first.path().join("results.parquet");
    let printed = python(
        "bots/eval",
        PYTHON_CHECK,
        &[&results.display().to_string(), PILOT, BASELINE],
    );
    assert_eq!(
        printed.trim(),
        (CELLS.len() * BUNDLES as usize * 3).to_string()
    );
}

#[test]
fn a_manifest_with_a_repeated_pairing_is_rejected() {
    let dir = TempDir::new().expect("a temporary directory");
    let path = dir.path().join("manifest.json");
    let manifest = json!({
        "eval_id": EVAL_ID,
        "bundles": 1,
        "pairings": [
            {"play": BASELINE, "draw": BASELINE},
            {"play": BASELINE, "draw": BASELINE},
        ],
    });
    fs::write(&path, manifest.to_string()).expect("the manifest writes");
    assert!(Manifest::read(&path).is_err());
}
