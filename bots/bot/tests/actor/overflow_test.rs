//! A decision that overflows the encoder ends its game: both seats' episodes
//! are dropped, the actor counts the overflow, and evaluation records the
//! game as an oracle fault.

use std::fs;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use mtg_bot::eval::manifest::Manifest;
use mtg_bot::eval::run::{run_eval, EvalOptions};
use mtg_bot::game::Failure;
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::metrics::names;
use mtg_bot::policy::NoNetwork;
use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::{DecisionPoint, PublicView};
use mtg_encode::{EncodeError, ObservationEncoder, ReferenceEncoder};
use serde_json::{json, Value};
use tempfile::TempDir;

use crate::support::{actor, dir_store, settings, shard_episodes, short_games, SharedOutput};

const GAMES: u64 = 3;
const ONE_IN_FLIGHT: usize = 1;
/// The encode call that fails: one in the first game, after both seats
/// have recorded decisions.
const FAILING_CALL: usize = 12;
/// More state tokens than `MAX_TOKENS`.
const TOO_MANY_TOKENS: usize = 600;
const EVAL_ID: &str = "overflow-eval";
/// Evaluation encodes only the decisions of a checkpoint seat. Every one
/// of them fails here, so the policy is never asked.
const PILOT: &str = "checkpoint:overflow-u00000001";
const PURPOSEFUL: &str = "bot:purposeful@1";
const CELL: &str = "ruby-storm/esper-goryos";
const GAMES_IN_FLIGHT: usize = 2;
const SEATS: u64 = 2;

/// The reference encoder, except that the calls in `failing` report a
/// state that does not fit the token budget.
struct OverflowOn {
    calls: Arc<AtomicUsize>,
    failing: RangeInclusive<usize>,
}

impl ObservationEncoder for OverflowOn {
    fn encode(&self, view: &PublicView, point: &mut DecisionPoint) -> Result<ObsRow, EncodeError> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        if self.failing.contains(&call) {
            return Err(EncodeError::TokenOverflow {
                tokens: TOO_MANY_TOKENS,
            });
        }
        ReferenceEncoder.encode(view, point)
    }
}

fn overflowing(failing: RangeInclusive<usize>) -> (GameEncoder, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let encoder = GameEncoder::new(OverflowOn {
        calls: Arc::clone(&calls),
        failing,
    });
    (encoder, calls)
}

fn overflows_reported(output: &SharedOutput) -> u64 {
    let bytes = output.0.lock().expect("not poisoned").clone();
    String::from_utf8(bytes)
        .expect("the metrics are text")
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|record| record[names::ENCODER_OVERFLOWS].as_u64())
        .sum()
}

#[test]
fn an_overflow_drops_both_episodes_and_is_counted() {
    let dir = TempDir::new().expect("a temporary directory");
    let (encoder, calls) = overflowing(FAILING_CALL..=FAILING_CALL);
    let mut settings = settings(ONE_IN_FLIGHT, GAMES);
    settings.game.encoder = encoder;
    let output = SharedOutput::default();
    let summary = actor(
        ActorMode::BehaviorCloning,
        NoNetwork,
        None,
        dir_store(dir.path()),
        settings,
        StopFlag::default(),
        output.clone(),
    )
    .run()
    .expect("the actor runs");
    assert!(calls.load(Ordering::SeqCst) > FAILING_CALL);
    assert_eq!(summary.games_started, GAMES, "{summary:?}");
    assert_eq!(summary.games_finished, GAMES - 1, "{summary:?}");
    assert_eq!(
        summary.failures.get(&Failure::EncoderOverflow),
        Some(&1),
        "{summary:?}"
    );
    assert_eq!(overflows_reported(&output), 1);
    let episodes: u64 = shard_episodes(dir.path())
        .iter()
        .map(|(_, episodes)| u64::try_from(episodes.len()).expect("small"))
        .sum();
    assert_eq!(episodes, SEATS * (GAMES - 1), "only the finished games");
}

fn manifest(dir: &Path) -> Manifest {
    let path = dir.join("manifest.json");
    let manifest = json!({
        "eval_id": EVAL_ID,
        "cells": [CELL],
        "bundles": 1,
        "pairings": [{"play": PILOT, "draw": PURPOSEFUL}],
        "checkpoints": dir,
        "choice": "sample",
        "output": "results.parquet",
    });
    fs::write(&path, manifest.to_string()).expect("the manifest writes");
    Manifest::read(&path).expect("the manifest reads")
}

#[test]
fn evaluation_records_an_overflow_as_an_oracle_fault() {
    let dir = TempDir::new().expect("a temporary directory");
    let (encoder, _) = overflowing(0..=usize::MAX);
    let mut options = EvalOptions {
        games_in_flight: GAMES_IN_FLIGHT,
        settings: short_games(),
    };
    options.settings.encoder = encoder;
    let records =
        run_eval(&manifest(dir.path()), &mut NoNetwork, &options).expect("the evaluation runs");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].oracle_faults, 1);
    assert_eq!(records[0].refusals, 0);
}
