//! The evaluation manifest, `eval/<eval-id>/manifest.json`:
//!
//! ```json
//! {
//!   "eval_id": "exp1-final",
//!   "cells": ["ruby-storm/esper-goryos", "esper-goryos/ruby-storm"],
//!   "bundles": 2000,
//!   "first_bundle": 0,
//!   "pairings": [
//!     {"play": "checkpoint:exp1-u00000200", "draw": "checkpoint:exp1-u00000200"},
//!     {"play": "bot:purposeful@1", "draw": "checkpoint:exp1-u00000200"},
//!     {"play": "checkpoint:exp1-u00000200", "draw": "bot:purposeful@1"}
//!   ],
//!   "checkpoints": "../../runs/exp1/checkpoints",
//!   "choice": "sample",
//!   "output": "results.parquet"
//! }
//! ```
//!
//! Every bundle plays each pairing once on the bundle's game seed. Paths
//! are relative to the manifest. Without `cells` the manifest plays the
//! four Experiment 1 seat-cells. `first_bundle` splits one evaluation
//! over several hosts. `choice` is `sample` (the contract's per-decision
//! uniforms) or `greedy`.

use std::fs;
use std::path::{Path, PathBuf};

use mtg_engine::soak::Matchup;
use serde::Deserialize;
use thiserror::Error;

use crate::decks::{experiment_cells, parse_cell};
use crate::players::{Player, PlayerError};
use crate::table::Choice;

#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("cannot read {path}: {message}")]
    Read { path: PathBuf, message: String },
    #[error("{cell} is not a seat-cell such as ruby-storm/esper-goryos")]
    Cell { cell: String },
    #[error("bad player in a pairing: {0}")]
    Player(#[from] PlayerError),
    #[error("{choice} is not a choice rule; use sample or greedy")]
    Choice { choice: String },
    #[error("the manifest lists the pairing {play} v {draw} twice")]
    RepeatedPairing { play: String, draw: String },
    #[error("a pairing with a checkpoint needs `checkpoints`")]
    NoCheckpoints,
}

#[derive(Debug, Deserialize)]
struct RawPairing {
    play: String,
    draw: String,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    eval_id: String,
    #[serde(default)]
    cells: Vec<String>,
    bundles: u32,
    #[serde(default)]
    first_bundle: u32,
    pairings: Vec<RawPairing>,
    checkpoints: Option<String>,
    #[serde(default = "default_choice")]
    choice: String,
    #[serde(default = "default_output")]
    output: String,
}

const SAMPLE: &str = "sample";
const GREEDY: &str = "greedy";
const DEFAULT_OUTPUT: &str = "results.parquet";
const CHOICES: [(&str, Choice); 2] = [(SAMPLE, Choice::Sample), (GREEDY, Choice::Greedy)];

fn default_choice() -> String {
    SAMPLE.to_owned()
}

fn default_output() -> String {
    DEFAULT_OUTPUT.to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    pub play: Player,
    pub draw: Player,
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub eval_id: String,
    pub cells: Vec<Matchup>,
    pub bundles: u32,
    pub first_bundle: u32,
    pub pairings: Vec<Pairing>,
    pub checkpoints: Option<PathBuf>,
    pub choice: Choice,
    pub output: PathBuf,
}

impl Manifest {
    pub fn read(path: &Path) -> Result<Self, ManifestError> {
        let read = |message: String| ManifestError::Read {
            path: path.to_owned(),
            message,
        };
        let text = fs::read_to_string(path).map_err(|error| read(error.to_string()))?;
        let raw: RawManifest =
            serde_json::from_str(&text).map_err(|error| read(error.to_string()))?;
        let base = path.parent().unwrap_or_else(|| Path::new(""));
        Self::from_raw(raw, base)
    }

    fn from_raw(raw: RawManifest, base: &Path) -> Result<Self, ManifestError> {
        let cells = if raw.cells.is_empty() {
            experiment_cells()
        } else {
            raw.cells
                .iter()
                .map(|cell| {
                    parse_cell(cell).ok_or_else(|| ManifestError::Cell { cell: cell.clone() })
                })
                .collect::<Result<_, _>>()?
        };
        let mut pairings: Vec<Pairing> = vec![];
        for raw_pairing in &raw.pairings {
            let pairing = Pairing {
                play: raw_pairing.play.parse()?,
                draw: raw_pairing.draw.parse()?,
            };
            if pairings.contains(&pairing) {
                return Err(ManifestError::RepeatedPairing {
                    play: raw_pairing.play.clone(),
                    draw: raw_pairing.draw.clone(),
                });
            }
            pairings.push(pairing);
        }
        let uses_checkpoint = pairings.iter().any(|pairing| {
            pairing.play.checkpoint().is_some() || pairing.draw.checkpoint().is_some()
        });
        if uses_checkpoint && raw.checkpoints.is_none() {
            return Err(ManifestError::NoCheckpoints);
        }
        let choice = CHOICES
            .iter()
            .find(|(name, _)| *name == raw.choice)
            .map(|(_, choice)| *choice)
            .ok_or(ManifestError::Choice { choice: raw.choice })?;
        Ok(Self {
            eval_id: raw.eval_id,
            cells,
            bundles: raw.bundles,
            first_bundle: raw.first_bundle,
            pairings,
            checkpoints: raw.checkpoints.map(|path| base.join(path)),
            choice,
            output: base.join(raw.output),
        })
    }
}
