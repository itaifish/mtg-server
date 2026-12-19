//! Golden encodings: one synthetic view per decision kind, pinned by the
//! SHA-256 of its row bytes in `fixtures/golden_views.json`. An encoder
//! change that alters a row must bump `encoder_version` in
//! `bots/contract/schema.json` before the fixture is rewritten, so a
//! changed encoding never ships under the old version.
//!
//! Rewrite the fixture with `MTG_ENCODE_REGENERATE=1 cargo test -p
//! mtg-encode golden`.

use std::env;
use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::vocab::{DecisionKind, Vocabulary};
use mtg_bots_contract::ENCODER_VERSION;
use mtg_encode::row_sha256;
use mtg_encode::synthetic::SeatCell;
use serde::{Deserialize, Serialize};

use crate::support::{encode_sample, generator};

const REGENERATE_VAR: &str = "MTG_ENCODE_REGENERATE";
const FIXTURE: &str = "golden_views.json";

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Golden {
    encoder_version: u32,
    views: Vec<GoldenView>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct GoldenView {
    seed: u64,
    play: String,
    draw: String,
    decision_kind: String,
    tokens: usize,
    candidates: usize,
    sha256: String,
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(FIXTURE)
}

fn current() -> Golden {
    let views = DecisionKind::ALL
        .iter()
        .zip(0u64..)
        .map(|(kind, seed)| {
            let cell = SeatCell::ALL[usize::try_from(seed).expect("small") % SeatCell::ALL.len()];
            let sample = generator().sample_with(seed, cell, *kind);
            let row = encode_sample(&sample);
            GoldenView {
                seed,
                play: cell.play.slug().to_owned(),
                draw: cell.draw.slug().to_owned(),
                decision_kind: kind.name().to_owned(),
                tokens: row.tokens().len(),
                candidates: row.candidates().len(),
                sha256: row_sha256(&row),
            }
        })
        .collect();
    Golden {
        encoder_version: ENCODER_VERSION,
        views,
    }
}

#[test]
fn the_golden_encodings_match_the_fixture() {
    let current = current();
    if env::var_os(REGENERATE_VAR).is_some() {
        let text = serde_json::to_string_pretty(&current).expect("serializes") + "\n";
        fs::write(fixture_path(), text).expect("the fixtures directory is writable");
    }
    let text = fs::read_to_string(fixture_path())
        .unwrap_or_else(|_| panic!("{FIXTURE} exists; set {REGENERATE_VAR}=1 to create it"));
    let pinned: Golden = serde_json::from_str(&text).expect("the fixture parses");
    assert!(
        pinned.views.len() >= 20,
        "the fixture pins at least 20 views"
    );
    if pinned.encoder_version == current.encoder_version {
        assert_eq!(
            pinned, current,
            "the encoding changed under encoder_version {ENCODER_VERSION}; bump encoder_version in bots/contract/schema.json, then set {REGENERATE_VAR}=1"
        );
    } else {
        panic!(
            "{FIXTURE} pins encoder_version {} but the contract is at {ENCODER_VERSION}; set {REGENERATE_VAR}=1",
            pinned.encoder_version
        );
    }
}
