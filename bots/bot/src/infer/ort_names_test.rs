//! The network must take exactly the contract's inputs, in order.

use mtg_bots_contract::constants::{onnx_input, onnx_output};

use crate::infer::error::LoadError;
use crate::infer::ort_model::check_names;

const OUTPUTS: [&str; 2] = [onnx_output::LOGITS, onnx_output::VALUE];
/// The v2 input that carried the preset deck id.
const DECK_ID: &str = "deck_id";

fn inputs() -> Vec<&'static str> {
    vec![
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
}

#[test]
fn the_contract_inputs_load() {
    assert!(check_names(inputs(), OUTPUTS).is_ok());
}

#[test]
fn an_extra_input_fails_the_load() {
    let mut names = inputs();
    names.push(DECK_ID);
    assert!(matches!(
        check_names(names, OUTPUTS),
        Err(LoadError::ExtraInput(name)) if name == DECK_ID
    ));
}

#[test]
fn a_missing_or_reordered_input_fails_the_load() {
    let mut missing = inputs();
    missing.pop();
    assert!(matches!(
        check_names(missing, OUTPUTS),
        Err(LoadError::MissingInput(onnx_input::CAND_MASK))
    ));
    let mut reordered = inputs();
    reordered.swap(0, 1);
    assert!(matches!(
        check_names(reordered, OUTPUTS),
        Err(LoadError::InputOrder { .. })
    ));
}

#[test]
fn a_missing_output_fails_the_load() {
    assert!(matches!(
        check_names(inputs(), [onnx_output::LOGITS]),
        Err(LoadError::MissingOutput(onnx_output::VALUE))
    ));
}
