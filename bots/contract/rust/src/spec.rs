//! `schema.json`, parsed. The build script turns its constants and slots into
//! Rust constants. This module keeps the rest: vocabularies, columns, the
//! parity tolerances and the ONNX tensor names.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::ids::hex;

pub const SCHEMA_JSON: &str = include_str!("../../schema.json");
pub const ENCODER_MD: &str = include_str!("../../encoder.md");
pub const ENCODER_VERSION_LOCK: &str = include_str!("../../encoder_version.lock");

static SPEC: LazyLock<Spec> = LazyLock::new(|| {
    serde_json::from_str(SCHEMA_JSON).expect("schema.json parses; the build script read it already")
});

/// The parsed `schema.json` compiled into this crate.
pub fn spec() -> &'static Spec {
    &SPEC
}

/// The hex SHA-256 of `sha256(encoder.md) || sha256(schema.json)`.
/// `encoder_version.lock` pins it next to `encoder_version`, so an edit to
/// either file fails the contract tests until a person decides whether the
/// edit changes the encoding (bump `encoder_version`) or not (update the
/// hash only).
pub fn spec_sha256() -> String {
    let mut outer = Sha256::new();
    outer.update(Sha256::digest(ENCODER_MD.as_bytes()));
    outer.update(Sha256::digest(SCHEMA_JSON.as_bytes()));
    hex(&outer.finalize())
}

#[derive(Debug, Deserialize)]
pub struct Spec {
    pub schema_version: u32,
    pub encoder_version: u32,
    pub constants: BTreeMap<String, serde_json::Number>,
    pub vocabularies: BTreeMap<String, VocabularySpec>,
    pub tokens: TokenSlots,
    pub candidates: CandidateSlots,
    pub card_features: CardFeatureSpec,
    pub stamp: Vec<String>,
    pub trajectory: Trajectory,
    pub observation: Observation,
    pub privileged: Privileged,
    pub parity: Parity,
    pub onnx: Onnx,
}

impl Spec {
    /// Resolves a size that is either a number or the name of a constant.
    /// `F_CAT`, `F_NUM` and `CAND_NUM` are the slot widths.
    pub fn size(&self, size: &Size) -> Option<usize> {
        let widths = [
            ("F_CAT", slot_width(&self.tokens.cat)),
            ("F_NUM", slot_width(&self.tokens.num)),
            ("CAND_NUM", slot_width(&self.candidates.num)),
        ];
        match size {
            Size::Fixed(size) => Some(*size),
            Size::Named(name) => widths
                .iter()
                .find(|(known, _)| known == name)
                .map(|(_, width)| *width)
                .or_else(|| {
                    self.constants
                        .get(name)?
                        .as_u64()
                        .and_then(|size| usize::try_from(size).ok())
                }),
        }
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.trajectory
            .columns
            .iter()
            .find(|column| column.name == name)
    }
}

fn slot_width(slots: &[Slot]) -> usize {
    slots.iter().map(|slot| slot.width.unwrap_or(1)).sum()
}

#[derive(Debug, Deserialize)]
pub struct VocabularySpec {
    pub capacity: usize,
    pub names: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Slot {
    pub name: String,
    pub vocabulary: Option<String>,
    pub scale: Option<f32>,
    pub width: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct TokenSlots {
    pub cat: Vec<Slot>,
    pub num: Vec<Slot>,
}

#[derive(Debug, Deserialize)]
pub struct CandidateSlots {
    pub num: Vec<Slot>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Size {
    Fixed(usize),
    Named(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct FixedSizeListType {
    pub item: Box<ColumnType>,
    pub size: Size,
}

/// The column type grammar of `schema.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ColumnType {
    Primitive(String),
    FixedSizeBinary { fixed_size_binary: Size },
    List { list: Box<ColumnType> },
    FixedSizeList { fixed_size_list: FixedSizeListType },
}

#[derive(Debug, Deserialize)]
pub struct Column {
    pub name: String,
    #[serde(rename = "type")]
    pub column_type: ColumnType,
    #[serde(default)]
    pub nullable: bool,
}

#[derive(Debug, Deserialize)]
pub struct Trajectory {
    pub metadata: Vec<String>,
    pub columns: Vec<Column>,
}

#[derive(Debug, Deserialize)]
pub struct Observation {
    pub columns: Vec<String>,
}

/// The trajectory columns no model input may read.
#[derive(Debug, Deserialize)]
pub struct Privileged {
    pub columns: Vec<String>,
}

/// The layout of `card_features.csv`: the named fixed columns, spare fixed
/// columns, then the hashed path and amount buckets.
#[derive(Debug, Deserialize)]
pub struct CardFeatureSpec {
    pub fixed: Vec<String>,
    pub reserved_fixed: usize,
    pub path_buckets: usize,
    pub amount_buckets: usize,
    pub hashes_per_path: usize,
    pub hash_domain: String,
}

#[derive(Debug, Deserialize)]
pub struct Parity {
    pub extra_columns: Vec<Column>,
    pub max_abs_diff: f64,
    pub max_kl: f64,
    pub top_gap: f64,
}

#[derive(Debug, Deserialize)]
pub struct Tensor {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<Size>,
    pub pad: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct Onnx {
    pub opset: u32,
    pub metadata_props: String,
    pub inputs: Vec<Tensor>,
    pub outputs: Vec<Tensor>,
}
