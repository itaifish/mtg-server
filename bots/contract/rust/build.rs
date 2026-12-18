use std::env;
use std::fmt::Write as _;
use std::fs;
use std::iter::repeat_n;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const CONTRACT_DIR: &str = "..";
const SCHEMA_FILE: &str = "schema.json";
const ENCODER_FILE: &str = "encoder.md";
const GENERATED_FILE: &str = "contract_constants.rs";

#[derive(Deserialize)]
struct Schema {
    schema_version: u32,
    constants: Constants,
    onnx: Onnx,
    tokens: Tokens,
    candidates: Candidates,
    trajectory: Trajectory,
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

/// Writes one `pub const` per slot with its first index, and the scale of
/// every position when the slots are numeric.
fn slot_module(out: &mut String, module: &str, slots: &[Slot], width: usize) {
    writeln!(out, "pub mod {module} {{").expect("writing to a String cannot fail");
    let mut index = 0;
    let mut scales = Vec::new();
    for slot in slots {
        let span = slot.width.unwrap_or(1);
        writeln!(
            out,
            "    pub const {}: usize = {index};",
            slot.name.to_uppercase()
        )
        .expect("writing to a String cannot fail");
        if span > 1 {
            writeln!(
                out,
                "    pub const {}_WIDTH: usize = {span};",
                slot.name.to_uppercase()
            )
            .expect("writing to a String cannot fail");
        }
        if let Some(scale) = slot.scale {
            scales.extend(repeat_n(scale, span));
        }
        index += span;
    }
    assert_eq!(
        index, width,
        "the {module} slots in schema.json do not add up to the declared width"
    );
    if !scales.is_empty() {
        let listed: Vec<String> = scales.iter().map(|scale| format!("{scale:?}")).collect();
        writeln!(
            out,
            "    pub const SCALES: [f32; {width}] = [{}];",
            listed.join(", ")
        )
        .expect("writing to a String cannot fail");
    }
    writeln!(out, "}}").expect("writing to a String cannot fail");
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Constants {
    f_cat: usize,
    f_num: usize,
    cand_num: usize,
    max_tokens: usize,
    max_decks: usize,
    turn_cap: u16,
    no_ref: i32,
    masked_log_prob: f32,
    episode_id_bytes: usize,
}

#[derive(Deserialize)]
struct Onnx {
    opset: u32,
    inputs: Vec<Named>,
    outputs: Vec<Named>,
}

/// Writes one `pub const NAME: &str` per name.
fn name_module<'a>(out: &mut String, module: &str, names: impl Iterator<Item = &'a str>) {
    writeln!(out, "pub mod {module} {{").expect("writing to a String cannot fail");
    for name in names {
        writeln!(
            out,
            "    pub const {}: &str = \"{name}\";",
            name.to_uppercase()
        )
        .expect("writing to a String cannot fail");
    }
    writeln!(out, "}}").expect("writing to a String cannot fail");
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
        out
    })
}

fn main() {
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let contract = manifest.join(CONTRACT_DIR);
    let schema_path = contract.join(SCHEMA_FILE);
    let encoder_path = contract.join(ENCODER_FILE);
    for path in [&schema_path, &encoder_path] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let schema_bytes = fs::read(&schema_path).expect("schema.json is readable");
    let encoder_bytes = fs::read(&encoder_path).expect("encoder.md is readable");
    let schema: Schema = serde_json::from_slice(&schema_bytes)
        .expect("schema.json matches the build script's model");

    let mut outer = Sha256::new();
    outer.update(Sha256::digest(&encoder_bytes));
    outer.update(Sha256::digest(&schema_bytes));
    let encoder_version = hex(&outer.finalize());

    let c = &schema.constants;
    let mut generated = format!(
        "pub const SCHEMA_VERSION: u32 = {};\n\
         pub const ENCODER_VERSION: &str = \"{}\";\n\
         pub const ONNX_OPSET: u32 = {};\n\
         pub const F_CAT: usize = {};\n\
         pub const F_NUM: usize = {};\n\
         pub const CAND_NUM: usize = {};\n\
         pub const MAX_TOKENS: usize = {};\n\
         pub const MAX_DECKS: usize = {};\n\
         pub const TURN_CAP: u16 = {};\n\
         pub const NO_REF: i32 = {};\n\
         pub const MASKED_LOG_PROB: f32 = {:?};\n\
         pub const EPISODE_ID_BYTES: usize = {};\n",
        schema.schema_version,
        encoder_version,
        schema.onnx.opset,
        c.f_cat,
        c.f_num,
        c.cand_num,
        c.max_tokens,
        c.max_decks,
        c.turn_cap,
        c.no_ref,
        c.masked_log_prob,
        c.episode_id_bytes,
    );
    slot_module(&mut generated, "cat_slot", &schema.tokens.cat, c.f_cat);
    slot_module(&mut generated, "num_slot", &schema.tokens.num, c.f_num);
    slot_module(
        &mut generated,
        "cand_num_slot",
        &schema.candidates.num,
        c.cand_num,
    );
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
    fs::write(Path::new(&out).join(GENERATED_FILE), generated).expect("OUT_DIR is writable");
}
