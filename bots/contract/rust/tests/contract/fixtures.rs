//! Fixture helpers shared by the integration tests. `golden_episodes.json`
//! describes the golden episodes as sparse slot maps, so the Rust and Python
//! tests build the same episodes from one file.

use std::env;
use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::constants::{CAND_NUM, F_CAT, F_NUM};
use mtg_bots_contract::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Outcome, PolicyStep, Steps,
};
use mtg_bots_contract::ids::{DeckId, DeckTable};
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::spec::{spec, Slot};
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Mode, Seat, Vocabulary};
use serde::Deserialize;
use serde_json::{Map, Value};

pub const REGENERATE_VAR: &str = "MTG_CONTRACT_REGENERATE";
const GOLDEN_FILE: &str = "golden_episodes.json";

pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

pub fn regenerating() -> bool {
    env::var_os(REGENERATE_VAR).is_some()
}

/// Compares `bytes` with the committed fixture, or rewrites the fixture when
/// `MTG_CONTRACT_REGENERATE` is set.
pub fn assert_fixture(name: &str, bytes: &[u8]) {
    let path = fixtures_dir().join(name);
    if regenerating() {
        fs::write(&path, bytes).expect("the fixtures directory is writable");
    }
    let committed = fs::read(&path)
        .unwrap_or_else(|_| panic!("{name} exists; set {REGENERATE_VAR}=1 to create it"));
    assert!(
        committed == bytes,
        "{name} differs from the committed fixture"
    );
}

#[derive(Deserialize)]
pub struct Golden {
    pub shards: Vec<GoldenShard>,
}

#[derive(Deserialize)]
pub struct GoldenShard {
    pub name: String,
    pub metadata: GoldenMetadata,
    pub episodes: Vec<GoldenEpisode>,
}

#[derive(Deserialize)]
pub struct GoldenMetadata {
    pub engine_commit: String,
    pub macro_version: u32,
    pub run_id: String,
    pub actor_id: String,
    pub mode: String,
}

#[derive(Deserialize)]
pub struct GoldenEpisode {
    pub id: String,
    pub seed: u64,
    pub seat: String,
    pub deck: String,
    pub opponent_deck: String,
    pub checkpoint: Option<String>,
    pub opponent_checkpoint: Option<String>,
    pub end: String,
    pub steps: Vec<GoldenStep>,
}

#[derive(Deserialize)]
pub struct GoldenStep {
    pub turn: u16,
    pub decision_kind: String,
    pub action: u16,
    pub logp: Option<f32>,
    pub value: Option<f32>,
    pub obs: GoldenObs,
}

#[derive(Deserialize)]
pub struct GoldenObs {
    pub tokens: Vec<GoldenToken>,
    pub candidates: Vec<GoldenCandidate>,
}

#[derive(Deserialize)]
pub struct GoldenToken {
    pub cat: Map<String, Value>,
    pub num: Map<String, Value>,
}

#[derive(Deserialize)]
pub struct GoldenCandidate {
    pub kind: String,
    pub refs: [i32; 2],
    pub num: [f32; CAND_NUM],
}

pub fn golden() -> Golden {
    let text =
        fs::read_to_string(fixtures_dir().join(GOLDEN_FILE)).expect("the golden episodes exist");
    serde_json::from_str(&text).expect("the golden episodes parse")
}

fn slot<'a>(slots: &'a [Slot], name: &str) -> (usize, &'a Slot) {
    let mut start = 0;
    for slot in slots {
        if slot.name == name {
            return (start, slot);
        }
        start += slot.width.unwrap_or(1);
    }
    panic!("schema.json has no slot {name}");
}

fn token(golden: &GoldenToken) -> Token {
    let mut token = Token {
        cat: [0; F_CAT],
        num: [0.0; F_NUM],
    };
    for (name, value) in &golden.cat {
        let (index, _) = slot(&spec().tokens.cat, name);
        token.cat[index] =
            i32::try_from(value.as_i64().expect("a categorical value is an integer"))
                .expect("fits an i32");
    }
    for (name, value) in &golden.num {
        let (start, _) = slot(&spec().tokens.num, name);
        let values: Vec<f64> = match value {
            Value::Array(values) => values
                .iter()
                .map(|value| value.as_f64().expect("a number"))
                .collect(),
            value => vec![value.as_f64().expect("a number")],
        };
        for (offset, value) in values.into_iter().enumerate() {
            token.num[start + offset] = value as f32;
        }
    }
    token
}

fn obs(golden: &GoldenObs, deck: DeckId) -> ObsRow {
    let tokens = golden.tokens.iter().map(token).collect();
    let candidates = golden
        .candidates
        .iter()
        .map(|candidate| EncodedCandidate {
            kind: CandKind::from_name(&candidate.kind).expect("a known cand_kind"),
            refs: candidate
                .refs
                .map(|code| TokenIndex::from_code(code).expect("a valid ref")),
            num: candidate.num,
        })
        .collect();
    ObsRow::new(deck, tokens, candidates).expect("the golden observation is valid")
}

const ENDS: [(&str, EpisodeEnd); 4] = [
    ("win", EpisodeEnd::Terminal(Outcome::Win)),
    ("loss", EpisodeEnd::Terminal(Outcome::Loss)),
    ("draw", EpisodeEnd::Terminal(Outcome::Draw)),
    ("truncated", EpisodeEnd::Truncated),
];

fn episode_id(hex: &str) -> EpisodeId {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(&hex[start..start + 2], 16).expect("hex"))
        .collect();
    EpisodeId(bytes.try_into().expect("16 bytes"))
}

pub fn episode(golden: &GoldenEpisode) -> Episode {
    let decks = DeckTable::embedded().expect("the deck table is valid");
    let deck = decks.id(&golden.deck).expect("a known deck");
    let decisions: Vec<(Decision, &GoldenStep)> = golden
        .steps
        .iter()
        .map(|step| {
            let kind = DecisionKind::from_name(&step.decision_kind).expect("a known decision_kind");
            (
                Decision::new(
                    step.turn,
                    kind,
                    obs(&step.obs, deck),
                    CandidateIndex(step.action),
                )
                .expect("valid"),
                step,
            )
        })
        .collect();
    let steps = match &golden.checkpoint {
        None => Steps::Cloned(
            decisions
                .into_iter()
                .map(|(decision, _)| decision)
                .collect(),
        ),
        Some(checkpoint) => Steps::Policy {
            checkpoint: checkpoint.parse().expect("a valid checkpoint id"),
            steps: decisions
                .into_iter()
                .map(|(decision, step)| PolicyStep {
                    decision,
                    logp: step.logp.expect("a policy step has a logp"),
                    value: step.value,
                })
                .collect(),
        },
    };
    let game = EpisodeGame {
        id: episode_id(&golden.id),
        seed: golden.seed,
        seat: Seat::from_name(&golden.seat).expect("a known seat"),
        deck,
        opponent_deck: decks.id(&golden.opponent_deck).expect("a known deck"),
        opponent_checkpoint: golden
            .opponent_checkpoint
            .as_deref()
            .map(|id| id.parse::<CheckpointId>().expect("valid")),
    };
    let end = ENDS
        .iter()
        .find(|(name, _)| *name == golden.end)
        .map(|(_, end)| *end)
        .expect("a known end");
    Episode::new(game, steps, end).expect("the golden episode is valid")
}

pub fn metadata(golden: &GoldenMetadata) -> ShardMetadata {
    ShardMetadata {
        engine_commit: golden.engine_commit.clone(),
        macro_version: golden.macro_version,
        run_id: golden.run_id.clone(),
        actor_id: golden.actor_id.clone(),
        mode: Mode::from_name(&golden.mode).expect("a known mode"),
    }
}
