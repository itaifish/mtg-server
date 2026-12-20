//! Fixture helpers shared by the integration tests. `golden_episodes.json`
//! describes the golden episodes as sparse slot maps, so the Rust and Python
//! tests build the same episodes from one file.

use std::env;
use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::constants::{cat_slot, CAND_NUM, F_CAT, F_NUM, NO_REF};
use mtg_bots_contract::episode::{
    Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Outcome, PolicyStep, Steps,
};
use mtg_bots_contract::ids::{CardId, DeckId, Tables};
use mtg_bots_contract::labels::{ListHash, PrivilegedLabels};
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::parts::PartId;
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

/// Writes `bytes` to the fixture when `MTG_CONTRACT_REGENERATE` is set.
pub fn write_fixture(name: &str, bytes: &[u8]) {
    if regenerating() {
        fs::write(fixtures_dir().join(name), bytes).expect("the fixtures directory is writable");
    }
}

pub fn read_fixture(name: &str) -> Vec<u8> {
    fs::read(fixtures_dir().join(name))
        .unwrap_or_else(|_| panic!("{name} exists; set {REGENERATE_VAR}=1 to create it"))
}

/// Compares `bytes` with the committed fixture, or rewrites the fixture when
/// `MTG_CONTRACT_REGENERATE` is set.
pub fn assert_fixture(name: &str, bytes: &[u8]) {
    write_fixture(name, bytes);
    assert!(
        read_fixture(name) == bytes,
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
    pub game_seed: u64,
    pub policy_seed: u64,
    pub seat: String,
    pub labels: GoldenLabels,
    pub checkpoint: Option<String>,
    pub opponent: String,
    pub end: String,
    pub steps: Vec<GoldenStep>,
}

#[derive(Deserialize)]
pub struct GoldenLabels {
    pub list_sha256: String,
    pub opponent_list_sha256: String,
    pub preset: Option<String>,
    pub opponent_preset: Option<String>,
}

#[derive(Deserialize)]
pub struct GoldenStep {
    pub game_step: u32,
    pub turn: u16,
    pub decision_kind: String,
    pub action: u16,
    pub logp: Option<f32>,
    pub value: Option<f32>,
    pub obs: GoldenObs,
}

#[derive(Deserialize)]
pub struct GoldenObs {
    pub tokens: Vec<GoldenSlots>,
    pub candidates: Vec<GoldenCandidate>,
}

#[derive(Deserialize)]
pub struct GoldenSlots {
    pub cat: Map<String, Value>,
    pub num: Map<String, Value>,
}

#[derive(Deserialize)]
pub struct GoldenCandidate {
    pub kind: String,
    pub card: Option<u32>,
    #[serde(default)]
    pub part: u32,
    pub refs: [i32; 2],
    pub num: Map<String, Value>,
}

pub fn golden() -> Golden {
    let text =
        fs::read_to_string(fixtures_dir().join(GOLDEN_FILE)).expect("the golden episodes exist");
    serde_json::from_str(&text).expect("the golden episodes parse")
}

fn slot_start(slots: &[Slot], name: &str) -> usize {
    let mut start = 0;
    for slot in slots {
        if slot.name == name {
            return start;
        }
        start += slot.width.unwrap_or(1);
    }
    panic!("schema.json has no slot {name}");
}

/// Writes sparse numeric values into `out`. A list fills consecutive
/// positions from the slot's start.
fn fill_num(slots: &[Slot], values: &Map<String, Value>, out: &mut [f32]) {
    for (name, value) in values {
        let start = slot_start(slots, name);
        let values: Vec<f64> = match value {
            Value::Array(values) => values
                .iter()
                .map(|value| value.as_f64().expect("a number"))
                .collect(),
            value => vec![value.as_f64().expect("a number")],
        };
        for (offset, value) in values.into_iter().enumerate() {
            out[start + offset] = value as f32;
        }
    }
}

fn token(golden: &GoldenSlots) -> Token {
    let mut token = Token {
        cat: [0; F_CAT],
        num: [0.0; F_NUM],
    };
    token.cat[cat_slot::LINK] = NO_REF;
    token.cat[cat_slot::LINK_SECOND] = NO_REF;
    for (name, value) in &golden.cat {
        let code = value.as_i64().expect("a categorical value is an integer");
        token.cat[slot_start(&spec().tokens.cat, name)] = i32::try_from(code).expect("fits an i32");
    }
    fill_num(&spec().tokens.num, &golden.num, &mut token.num);
    token
}

fn candidate(golden: &GoldenCandidate) -> EncodedCandidate {
    let mut num = [0.0; CAND_NUM];
    fill_num(&spec().candidates.num, &golden.num, &mut num);
    EncodedCandidate {
        kind: CandKind::from_name(&golden.kind).expect("a known cand_kind"),
        card: golden.card.map(CardId),
        part: PartId(golden.part),
        refs: golden
            .refs
            .map(|code| TokenIndex::from_code(code).expect("a valid ref")),
        num,
    }
}

pub fn obs(golden: &GoldenObs) -> ObsRow {
    ObsRow::new(
        golden.tokens.iter().map(token).collect(),
        golden.candidates.iter().map(candidate).collect(),
    )
    .expect("the golden observation is valid")
}

const ENDS: [(&str, EpisodeEnd); 4] = [
    ("win", EpisodeEnd::Terminal(Outcome::Win)),
    ("loss", EpisodeEnd::Terminal(Outcome::Loss)),
    ("draw", EpisodeEnd::Terminal(Outcome::Draw)),
    ("turn_cap", EpisodeEnd::TurnCap),
];

fn episode_id(hex: &str) -> EpisodeId {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|start| u8::from_str_radix(&hex[start..start + 2], 16).expect("hex"))
        .collect();
    EpisodeId(bytes.try_into().expect("16 bytes"))
}

pub fn deck(slug: &str) -> DeckId {
    Tables::embedded().decks.latest(slug).expect("a known deck")
}

pub fn labels(golden: &GoldenLabels) -> PrivilegedLabels {
    PrivilegedLabels {
        list_sha256: ListHash::from_hex(&golden.list_sha256).expect("a hex hash"),
        opponent_list_sha256: ListHash::from_hex(&golden.opponent_list_sha256).expect("a hex hash"),
        preset: golden.preset.as_deref().map(deck),
        opponent_preset: golden.opponent_preset.as_deref().map(deck),
    }
}

pub fn episode(golden: &GoldenEpisode) -> Episode {
    let decisions: Vec<(Decision, &GoldenStep)> = golden
        .steps
        .iter()
        .map(|step| {
            let kind = DecisionKind::from_name(&step.decision_kind).expect("a known decision_kind");
            let decision = Decision::new(
                step.game_step,
                step.turn,
                kind,
                obs(&step.obs),
                CandidateIndex(step.action),
            );
            (decision.expect("valid"), step)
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
        game_seed: golden.game_seed,
        policy_seed: golden.policy_seed,
        seat: Seat::from_name(&golden.seat).expect("a known seat"),
        labels: labels(&golden.labels),
        opponent: golden.opponent.parse().expect("a valid opponent"),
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

/// Every observation row of the golden episodes, in file order.
pub fn golden_rows() -> Vec<ObsRow> {
    golden()
        .shards
        .iter()
        .flat_map(|shard| shard.episodes.iter().map(episode).collect::<Vec<_>>())
        .flat_map(|episode| {
            episode
                .steps()
                .decisions()
                .map(|decision| decision.obs().clone())
                .collect::<Vec<_>>()
        })
        .collect()
}
