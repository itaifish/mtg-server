//! `schema.json`, parsed. The build script turns its constants and slots into
//! Rust constants. This module keeps the rest: vocabularies, columns and the
//! ONNX tensor names.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

pub const SCHEMA_JSON: &str = include_str!("../../schema.json");
pub const ENCODER_MD: &str = include_str!("../../encoder.md");

static SPEC: LazyLock<Spec> = LazyLock::new(|| {
    serde_json::from_str(SCHEMA_JSON).expect("schema.json parses; the build script read it already")
});

/// The parsed `schema.json` compiled into this crate.
pub fn spec() -> &'static Spec {
    &SPEC
}

#[derive(Debug, Deserialize)]
pub struct Spec {
    pub schema_version: u32,
    pub constants: BTreeMap<String, serde_json::Number>,
    pub vocabularies: BTreeMap<String, Vec<String>>,
    pub tokens: TokenSlots,
    pub candidates: CandidateSlots,
    pub trajectory: Trajectory,
    pub observation: Observation,
    pub onnx: Onnx,
}

impl Spec {
    /// Resolves a size that is either a number or the name of a constant.
    pub fn size(&self, size: &Size) -> Option<usize> {
        match size {
            Size::Fixed(size) => Some(*size),
            Size::Named(name) => self
                .constants
                .get(name)?
                .as_u64()
                .and_then(|size| usize::try_from(size).ok()),
        }
    }

    pub fn column(&self, name: &str) -> Option<&Column> {
        self.trajectory
            .columns
            .iter()
            .find(|column| column.name == name)
    }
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

#[derive(Debug, Clone, Deserialize)]
pub struct DictionaryType {
    pub index: String,
    pub value: String,
}

/// The column type grammar of `schema.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ColumnType {
    Primitive(String),
    FixedSizeBinary { fixed_size_binary: Size },
    List { list: Box<ColumnType> },
    FixedSizeList { fixed_size_list: FixedSizeListType },
    Dictionary { dictionary: DictionaryType },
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

#[derive(Debug, Deserialize)]
pub struct Tensor {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<Size>,
}

#[derive(Debug, Deserialize)]
pub struct Onnx {
    pub opset: u32,
    pub inputs: Vec<Tensor>,
    pub outputs: Vec<Tensor>,
}
