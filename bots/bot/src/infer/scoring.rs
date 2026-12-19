//! One row's result from the network's outputs, with the contract's masked
//! log-softmax, sampling and greedy rules from `mtg_bots_contract::sampling`.

use mtg_bots_contract::sampling::{greedy, masked_log_softmax, sample};
use mtg_bots_contract::ContractError;
use thiserror::Error;

/// How a request picks its actions.
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    /// One uniform draw per row, in row order.
    Sample(Vec<f64>),
    Greedy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowSelection {
    Sample(f64),
    Greedy,
}

impl Selection {
    /// The selection of row `row`. A `Sample` holds one draw per row, which
    /// the request decoder checks.
    pub fn row(&self, row: usize) -> RowSelection {
        match self {
            Self::Sample(uniforms) => RowSelection::Sample(uniforms[row]),
            Self::Greedy => RowSelection::Greedy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowAct {
    pub action: u16,
    pub logp: f32,
    pub value: f32,
}

#[derive(Debug, Error)]
pub enum RowError {
    #[error("the network returned a non-finite logit or value")]
    NonFinite,
    #[error(transparent)]
    Contract(#[from] ContractError),
}

pub type RowResult = Result<RowAct, RowError>;

/// Scores one row from the logits of its real candidates, which are all
/// legal: a row lists exactly its legal candidates.
pub fn score_row(logits: &[f32], value: f32, selection: RowSelection) -> RowResult {
    if !value.is_finite() || logits.iter().any(|logit| !logit.is_finite()) {
        return Err(RowError::NonFinite);
    }
    let legal = vec![true; logits.len()];
    let log_probs = masked_log_softmax(logits, &legal)?;
    let action = match selection {
        RowSelection::Sample(uniform) => sample(&log_probs, &legal, uniform)?,
        RowSelection::Greedy => greedy(&log_probs, &legal)?,
    };
    Ok(RowAct {
        action: action.0,
        logp: log_probs[usize::from(action.0)],
        value,
    })
}
