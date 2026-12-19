//! The Rust and PyTorch parity gate: the network's logits for one row, from
//! each runtime, compared as log-probabilities with the tolerances in
//! `schema.json`. Both runtimes turn logits into log-probabilities with
//! `sampling::masked_log_softmax`, so the comparison never depends on how an
//! execution provider computes a softmax.

use crate::error::ContractError;
use crate::sampling::masked_log_softmax;
use crate::spec::spec;

/// The differences between the expected and the actual output of one row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowParity {
    /// The largest absolute difference over the log-probabilities and the
    /// value.
    pub max_abs_diff: f64,
    /// KL(expected || actual) over the candidates.
    pub kl: f64,
    /// Whether the actual top candidate is the expected one. A row whose
    /// two best expected candidates are within `top_gap` of each other
    /// always agrees.
    pub top_agrees: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub max_abs_diff: f64,
    pub max_kl: f64,
    pub top_gap: f64,
}

impl Tolerance {
    /// The fp32 gates from `schema.json`.
    pub fn from_spec() -> Self {
        let parity = &spec().parity;
        Self {
            max_abs_diff: parity.max_abs_diff,
            max_kl: parity.max_kl,
            top_gap: parity.top_gap,
        }
    }

    pub fn passes(&self, row: &RowParity) -> bool {
        row.max_abs_diff <= self.max_abs_diff && row.kl <= self.max_kl && row.top_agrees
    }
}

fn top_two(values: &[f32]) -> (usize, f64) {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|left, right| {
        values[*right]
            .total_cmp(&values[*left])
            .then(left.cmp(right))
    });
    let gap = order.get(1).map_or(f64::INFINITY, |second| {
        f64::from(values[order[0]]) - f64::from(values[*second])
    });
    (order[0], gap)
}

/// Compares one row. Every logit is a legal candidate: a parity row holds
/// only the row's real candidates.
pub fn compare_row(
    expected_logits: &[f32],
    actual_logits: &[f32],
    expected_value: f32,
    actual_value: f32,
    tolerance: &Tolerance,
) -> Result<RowParity, ContractError> {
    if expected_logits.len() != actual_logits.len() {
        return Err(ContractError::MaskLength {
            values: actual_logits.len(),
            mask: expected_logits.len(),
        });
    }
    let legal = vec![true; expected_logits.len()];
    let expected = masked_log_softmax(expected_logits, &legal)?;
    let actual = masked_log_softmax(actual_logits, &legal)?;
    let pairs = || {
        expected
            .iter()
            .zip(&actual)
            .map(|(expected, actual)| (f64::from(*expected), f64::from(*actual)))
    };
    let value_diff = (f64::from(expected_value) - f64::from(actual_value)).abs();
    let max_abs_diff = pairs()
        .map(|(expected, actual)| (expected - actual).abs())
        .fold(value_diff, f64::max);
    let kl = pairs()
        .map(|(expected, actual)| expected.exp() * (expected - actual))
        .sum::<f64>()
        .max(0.0);
    let (expected_top, gap) = top_two(&expected);
    let (actual_top, _) = top_two(&actual);
    let top_agrees = gap <= tolerance.top_gap || expected_top == actual_top;
    Ok(RowParity {
        max_abs_diff,
        kl,
        top_agrees,
    })
}
