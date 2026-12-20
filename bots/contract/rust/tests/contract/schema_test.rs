use arrow_schema::{DataType, SchemaRef};
use mtg_bots_contract::constants::{
    column, onnx_input, onnx_output, stamp_key, CAND_NUM, F_CARD, F_CAT, F_NUM,
};
use mtg_bots_contract::schema::{
    decode_schema_message, observation_schema, parity_schema, schema_message, trajectory_schema,
};
use mtg_bots_contract::spec::{spec, Size};

use crate::fixtures::{assert_fixture, read_fixture};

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
    let checkpoint = schema
        .field_with_name(column::CHECKPOINT_ID)
        .expect("listed");
    assert_eq!(checkpoint.data_type(), &DataType::Utf8);
    assert!(schema
        .field_with_name(column::POLICY_VERSION)
        .expect("listed")
        .is_nullable());
}

#[test]
fn the_observation_and_parity_schemas_extend_the_listed_columns() {
    let names: Vec<String> = observation_schema()
        .fields()
        .iter()
        .map(|field| field.name().clone())
        .collect();
    assert_eq!(names, spec().observation.columns);
    let parity: Vec<String> = parity_schema()
        .fields()
        .iter()
        .map(|field| field.name().clone())
        .collect();
    let extra: Vec<String> = spec()
        .parity
        .extra_columns
        .iter()
        .map(|column| column.name.clone())
        .collect();
    assert_eq!(parity, [names, extra].concat());
}

/// No list, deck, preset or label name may reach a model input.
const LABEL_WORDS: [&str; 4] = ["deck", "list", "preset", "family"];

#[test]
fn the_observation_columns_are_exactly_the_allowlist() {
    assert_eq!(
        spec().observation.columns,
        [
            column::TOKENS_CAT,
            column::TOKENS_NUM,
            column::CAND_KIND,
            column::CAND_CARD,
            column::CAND_PART,
            column::CAND_REF,
            column::CAND_NUM,
        ]
    );
}

#[test]
fn the_privileged_columns_are_trajectory_columns_and_never_observations() {
    assert_eq!(
        spec().privileged.columns,
        [
            column::LIST_SHA256,
            column::OPPONENT_LIST_SHA256,
            column::PRESET_DECK_ID,
            column::OPPONENT_PRESET_DECK_ID,
            column::GAME_SEED,
            column::POLICY_SEED,
            column::OPPONENT,
            column::CHECKPOINT_ID,
            column::POLICY_VERSION,
        ]
    );
    for name in &spec().privileged.columns {
        assert!(
            spec().column(name).is_some(),
            "{name} is a trajectory column"
        );
        assert!(
            !spec().observation.columns.contains(name),
            "{name} is privileged"
        );
    }
}

/// The ONNX inputs, exactly and in order. A new input is a contract change
/// that this list must name.
const ONNX_INPUTS: [&str; 9] = [
    "tokens_cat",
    "tokens_num",
    "token_mask",
    "cand_kind",
    "cand_card",
    "cand_part",
    "cand_ref",
    "cand_num",
    "cand_mask",
];

#[test]
fn the_onnx_inputs_are_exactly_the_allowlist() {
    let names: Vec<&str> = spec()
        .onnx
        .inputs
        .iter()
        .map(|input| input.name.as_str())
        .collect();
    assert_eq!(names, ONNX_INPUTS);
}

#[test]
fn no_model_input_is_named_for_a_list_or_a_label() {
    let names = spec()
        .observation
        .columns
        .iter()
        .chain(spec().onnx.inputs.iter().map(|input| &input.name));
    for name in names {
        assert!(
            LABEL_WORDS.iter().all(|word| !name.contains(word)),
            "{name} names a list or a label"
        );
    }
}

#[test]
fn the_widths_come_from_the_slots() {
    assert_eq!(spec().size(&Size::Named("F_CAT".to_owned())), Some(F_CAT));
    assert_eq!(F_CAT, 19);
    assert_eq!(F_NUM, 47);
    assert_eq!(CAND_NUM, 8);
    assert_eq!(F_CARD, 4416);
}

/// Pins this crate's schema message, then checks that the Python message
/// decodes to a schema whose arrow-rs message is byte-identical to this one.
fn check_schema_messages(name: &str, schema: &SchemaRef) {
    let ours = schema_message(schema);
    assert_fixture(&format!("{name}.rust.bin"), &ours);
    let python = read_fixture(&format!("{name}.python.bin"));
    let decoded = decode_schema_message(&python).expect("the Python schema message decodes");
    assert_eq!(&decoded, schema.as_ref());
    assert!(
        schema_message(&decoded) == ours,
        "the Python schema encodes to different bytes"
    );
}

#[test]
fn the_schemas_match_python() {
    check_schema_messages("trajectory_schema", &trajectory_schema());
    check_schema_messages("observation_schema", &observation_schema());
    check_schema_messages("parity_schema", &parity_schema());
}

#[test]
fn the_onnx_contract_names_logits_and_the_stamp() {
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
            onnx_input::CAND_CARD,
            onnx_input::CAND_PART,
            onnx_input::CAND_REF,
            onnx_input::CAND_NUM,
            onnx_input::CAND_MASK,
        ]
    );
    assert!(
        spec().onnx.inputs.iter().all(|input| input.pad.is_some()),
        "every input states its pad value"
    );
    let outputs: Vec<&str> = spec()
        .onnx
        .outputs
        .iter()
        .map(|output| output.name.as_str())
        .collect();
    assert_eq!(outputs, [onnx_output::LOGITS, onnx_output::VALUE]);
    assert_eq!(spec().onnx.metadata_props, "stamp");
    assert_eq!(
        spec().stamp.first().map(String::as_str),
        Some(stamp_key::SCHEMA_VERSION)
    );
}
