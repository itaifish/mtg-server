//! The interface between the batcher and a network runtime, so the service
//! can be tested without ONNX Runtime.

use mtg_bots_contract::collate::Collated;
use mtg_bots_contract::constants::onnx_output;
use thiserror::Error;

/// The network outputs for one batch, row-major: `logits` holds
/// `batch * candidates` values and `values` holds `batch`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelOutput {
    pub logits: Vec<f32>,
    pub values: Vec<f32>,
}

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("ONNX Runtime failed: {0}")]
    Runtime(String),
    #[error("the network returned {found} {output} values where the batch needs {expected}")]
    Shape {
        output: &'static str,
        expected: usize,
        found: usize,
    },
}

impl ModelOutput {
    pub fn check(&self, inputs: &Collated) -> Result<(), ModelError> {
        let expected = [
            (
                onnx_output::LOGITS,
                inputs.batch * inputs.candidates,
                self.logits.len(),
            ),
            (onnx_output::VALUE, inputs.batch, self.values.len()),
        ];
        match expected
            .into_iter()
            .find(|(_, expected, found)| expected != found)
        {
            Some((output, expected, found)) => Err(ModelError::Shape {
                output,
                expected,
                found,
            }),
            None => Ok(()),
        }
    }
}

/// One loaded network. A model runs one batch at a time.
pub trait Model: Send + 'static {
    fn run(&mut self, inputs: &Collated) -> Result<ModelOutput, ModelError>;
}
