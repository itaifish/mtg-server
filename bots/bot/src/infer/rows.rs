//! Runs observation rows through a network in groups that fit the batch
//! limits, and returns the outputs in row order.

use std::iter;
use std::mem;
use std::num::NonZeroUsize;

use mtg_bots_contract::collate::collate;
use mtg_bots_contract::tensors::ObsRow;

use crate::infer::config::BatchLimits;
use crate::infer::model::{Model, ModelError};

/// The logits of the row's real candidates, and its value.
#[derive(Debug, Clone, PartialEq)]
pub struct RowOutput {
    pub logits: Vec<f32>,
    pub value: f32,
}

/// Splits row positions into groups whose row count times widest token
/// count is at most `max_row_tokens`. A row wider than `max_row_tokens` gets
/// a group with no other row.
///
/// Rows go in order of token count, so each group pads to a width close to
/// that of its rows. For example, with 1,000 row-tokens, 20 rows of 30
/// tokens and 10 rows of 90 tokens make one group of the 20 short rows (600)
/// and one of the 10 long rows (900).
pub fn token_groups(tokens: &[usize], max_row_tokens: NonZeroUsize) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..tokens.len()).collect();
    order.sort_by_key(|&row| tokens[row]);
    let mut groups = Vec::new();
    let mut group = Vec::new();
    for row in order {
        let full = (group.len() + 1) * tokens[row] > max_row_tokens.get();
        if full && !group.is_empty() {
            groups.push(mem::take(&mut group));
        }
        group.push(row);
    }
    if !group.is_empty() {
        groups.push(group);
    }
    groups
}

/// One output per row, in the order of `rows`.
pub fn run_rows(
    model: &mut dyn Model,
    rows: &[ObsRow],
    limits: BatchLimits,
) -> Result<Vec<RowOutput>, ModelError> {
    let tokens: Vec<usize> = rows.iter().map(|row| row.tokens().len()).collect();
    let mut outputs: Vec<Option<RowOutput>> = iter::repeat_with(|| None).take(rows.len()).collect();
    for group in token_groups(&tokens, limits.max_row_tokens) {
        let picked: Vec<&ObsRow> = group.iter().map(|&row| &rows[row]).collect();
        let inputs = collate(&picked);
        let output = model.run(&inputs)?;
        output.check(&inputs)?;
        for (b, &row) in group.iter().enumerate() {
            let start = b * inputs.candidates;
            outputs[row] = Some(RowOutput {
                logits: output.logits[start..start + rows[row].candidates().len()].to_vec(),
                value: output.values[b],
            });
        }
    }
    Ok(outputs.into_iter().flatten().collect())
}
