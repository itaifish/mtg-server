use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::iter::repeat_n;
use std::path::PathBuf;

use serde::Deserialize;

const CONTRACT_DIR: &str = "..";
const SCHEMA_FILE: &str = "schema.json";
const GENERATED_FILE: &str = "contract_constants.rs";
const WRITE: &str = "writing to a String cannot fail";

#[derive(Deserialize)]
struct Schema {
    schema_version: u32,
    encoder_version: u32,
    constants: Constants,
    vocabularies: BTreeMap<String, Vocabulary>,
    tokens: Tokens,
    candidates: Candidates,
    stamp: Vec<String>,
    trajectory: Trajectory,
    onnx: Onnx,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Constants {
    max_tokens: usize,
    max_candidates: usize,
    card_capacity: usize,
    deck_capacity: usize,
    posterior_other_slot: usize,
    turn_cap: u16,
    no_ref: i32,
    ref_shift: i64,
    masked_log_prob: f32,
    episode_id_bytes: usize,
    cand_refs: usize,
}

#[derive(Deserialize)]
struct Vocabulary {
    capacity: usize,
    names: Vec<String>,
}

#[derive(Deserialize)]
struct Tokens {
    cat: Vec<Slot>,
    num: Vec<Slot>,
}

#[derive(Deserialize)]
struct Candidates {
    num: Vec<Slot>,
}

#[derive(Deserialize)]
struct Slot {
    name: String,
    scale: Option<f32>,
    width: Option<usize>,
}

#[derive(Deserialize)]
struct Trajectory {
    metadata: Vec<String>,
    columns: Vec<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
struct Onnx {
    opset: u32,
    inputs: Vec<Named>,
    outputs: Vec<Named>,
}

/// Writes one `pub const` per slot with its first index, a `_WIDTH` constant
/// for a slot wider than one, and the scale of every position when the slots
/// are numeric. Returns the total width.
fn slot_module(out: &mut String, module: &str, slots: &[Slot]) -> usize {
    writeln!(out, "pub mod {module} {{").expect(WRITE);
    let mut index = 0;
    let mut scales = Vec::new();
    for slot in slots {
        let span = slot.width.unwrap_or(1);
        let name = slot.name.to_uppercase();
        writeln!(out, "    pub const {name}: usize = {index};").expect(WRITE);
        if span > 1 {
            writeln!(out, "    pub const {name}_WIDTH: usize = {span};").expect(WRITE);
        }
        if let Some(scale) = slot.scale {
            scales.extend(repeat_n(scale, span));
        }
        index += span;
    }
    if !scales.is_empty() {
        let listed: Vec<String> = scales.iter().map(|scale| format!("{scale:?}")).collect();
        writeln!(
            out,
            "    pub const SCALES: [f32; {index}] = [{}];",
            listed.join(", ")
        )
        .expect(WRITE);
    }
    writeln!(out, "}}").expect(WRITE);
    index
}

/// Writes one `pub const NAME: &str` per name.
fn name_module<'a>(out: &mut String, module: &str, names: impl Iterator<Item = &'a str>) {
    writeln!(out, "pub mod {module} {{").expect(WRITE);
    for name in names {
        writeln!(
            out,
            "    pub const {}: &str = \"{name}\";",
            name.to_uppercase()
        )
        .expect(WRITE);
    }
    writeln!(out, "}}").expect(WRITE);
}

fn main() {
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let schema_path = manifest.join(CONTRACT_DIR).join(SCHEMA_FILE);
    println!("cargo:rerun-if-changed={}", schema_path.display());
    let schema_bytes = fs::read(&schema_path).expect("schema.json is readable");
    let schema: Schema = serde_json::from_slice(&schema_bytes)
        .expect("schema.json matches the build script's model");

    let mut generated = String::new();
    let f_cat = slot_module(&mut generated, "cat_slot", &schema.tokens.cat);
    let f_num = slot_module(&mut generated, "num_slot", &schema.tokens.num);
    let cand_num = slot_module(&mut generated, "cand_num_slot", &schema.candidates.num);
    let c = &schema.constants;
    assert!(
        c.posterior_other_slot < c.deck_capacity,
        "POSTERIOR_OTHER_SLOT must be a deck slot"
    );
    let constants = [
        ("SCHEMA_VERSION", "u32", schema.schema_version.to_string()),
        ("ENCODER_VERSION", "u32", schema.encoder_version.to_string()),
        ("ONNX_OPSET", "u32", schema.onnx.opset.to_string()),
        ("F_CAT", "usize", f_cat.to_string()),
        ("F_NUM", "usize", f_num.to_string()),
        ("CAND_NUM", "usize", cand_num.to_string()),
        ("MAX_TOKENS", "usize", c.max_tokens.to_string()),
        ("MAX_CANDIDATES", "usize", c.max_candidates.to_string()),
        ("CARD_CAPACITY", "usize", c.card_capacity.to_string()),
        ("DECK_CAPACITY", "usize", c.deck_capacity.to_string()),
        (
            "POSTERIOR_OTHER_SLOT",
            "usize",
            c.posterior_other_slot.to_string(),
        ),
        ("TURN_CAP", "u16", c.turn_cap.to_string()),
        ("NO_REF", "i32", c.no_ref.to_string()),
        ("REF_SHIFT", "i64", c.ref_shift.to_string()),
        ("MASKED_LOG_PROB", "f32", format!("{:?}", c.masked_log_prob)),
        ("EPISODE_ID_BYTES", "usize", c.episode_id_bytes.to_string()),
        ("CAND_REFS", "usize", c.cand_refs.to_string()),
    ];
    for (name, kind, value) in constants {
        writeln!(generated, "pub const {name}: {kind} = {value};").expect(WRITE);
    }
    writeln!(generated, "pub mod vocab_capacity {{").expect(WRITE);
    for (key, vocabulary) in &schema.vocabularies {
        assert!(
            vocabulary.names.len() <= vocabulary.capacity,
            "vocabulary {key} is over its capacity"
        );
        writeln!(
            generated,
            "    pub const {}: usize = {};",
            key.to_uppercase(),
            vocabulary.capacity
        )
        .expect(WRITE);
    }
    writeln!(generated, "}}").expect(WRITE);
    name_module(
        &mut generated,
        "column",
        schema
            .trajectory
            .columns
            .iter()
            .map(|column| column.name.as_str()),
    );
    name_module(
        &mut generated,
        "metadata_key",
        schema.trajectory.metadata.iter().map(String::as_str),
    );
    name_module(
        &mut generated,
        "stamp_key",
        schema.stamp.iter().map(String::as_str),
    );
    name_module(
        &mut generated,
        "onnx_input",
        schema.onnx.inputs.iter().map(|input| input.name.as_str()),
    );
    name_module(
        &mut generated,
        "onnx_output",
        schema
            .onnx
            .outputs
            .iter()
            .map(|output| output.name.as_str()),
    );
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join(GENERATED_FILE), generated).expect("OUT_DIR is writable");
}
