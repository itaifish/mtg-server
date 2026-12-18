use mtg_bots_contract::constants::{
    column, onnx_input, onnx_output, ENCODER_VERSION, ONNX_OPSET, SCHEMA_VERSION,
};
use std::fs;

use arrow_schema::SchemaRef;
use mtg_bots_contract::schema::{
    decode_schema_message, observation_schema, schema_message, trajectory_schema,
};
use mtg_bots_contract::spec::{spec, ENCODER_MD, SCHEMA_JSON};
use sha2::{Digest, Sha256};

use crate::fixtures::{assert_fixture, fixtures_dir};

#[test]
fn the_encoder_version_hashes_both_spec_files() {
    let mut outer = Sha256::new();
    outer.update(Sha256::digest(ENCODER_MD.as_bytes()));
    outer.update(Sha256::digest(SCHEMA_JSON.as_bytes()));
    let expected: String = outer
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(ENCODER_VERSION, expected);
}

#[test]
fn the_versions_come_from_schema_json() {
    assert_eq!(SCHEMA_VERSION, spec().schema_version);
    assert_eq!(ONNX_OPSET, spec().onnx.opset);
}

#[test]
fn the_trajectory_schema_lists_every_column_in_order() {
    let schema = trajectory_schema();
    let names: Vec<&str> = schema
        .fields()
        .iter()
        .map(|field| field.name().as_str())
        .collect();
    let listed: Vec<&str> = spec()
        .trajectory
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(names, listed);
    assert_eq!(names.first(), Some(&column::EPISODE_ID));
}

#[test]
fn the_observation_schema_is_the_listed_subset() {
    let names: Vec<String> = observation_schema()
        .fields()
        .iter()
        .map(|field| field.name().clone())
        .collect();
    assert_eq!(names, spec().observation.columns);
}

/// Pins this crate's schema message, then checks that the Python message
/// decodes to a schema whose arrow-rs message is byte-identical to this one.
fn check_schema_messages(name: &str, schema: &SchemaRef) {
    let ours = schema_message(schema);
    assert_fixture(&format!("{name}.rust.bin"), &ours);
    let python = fs::read(fixtures_dir().join(format!("{name}.python.bin")))
        .expect("the Python tests wrote the fixture");
    let decoded = decode_schema_message(&python).expect("the Python schema message decodes");
    assert_eq!(&decoded, schema.as_ref());
    assert!(
        schema_message(&decoded) == ours,
        "the Python schema encodes to different bytes"
    );
}

#[test]
fn the_trajectory_schema_matches_python() {
    check_schema_messages("trajectory_schema", &trajectory_schema());
}

#[test]
fn the_observation_schema_matches_python() {
    check_schema_messages("observation_schema", &observation_schema());
}

#[test]
fn the_onnx_names_come_from_schema_json() {
    let inputs: Vec<&str> = spec()
        .onnx
        .inputs
        .iter()
        .map(|input| input.name.as_str())
        .collect();
    assert_eq!(
        inputs,
        [
            onnx_input::TOKENS_CAT,
            onnx_input::TOKENS_NUM,
            onnx_input::TOKEN_MASK,
            onnx_input::CAND_KIND,
            onnx_input::CAND_REF,
            onnx_input::CAND_NUM,
            onnx_input::CAND_MASK,
            onnx_input::DECK_ID,
        ]
    );
    let outputs: Vec<&str> = spec()
        .onnx
        .outputs
        .iter()
        .map(|output| output.name.as_str())
        .collect();
    assert_eq!(outputs, [onnx_output::LOG_PROBS, onnx_output::VALUE]);
}
