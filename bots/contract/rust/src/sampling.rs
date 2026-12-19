//! Log-probabilities and action choice from one row of logits, as
//! `encoder.md` fixes them. `prob_vectors.json` holds the shared test vectors.

use sha2::{Digest, Sha256};

use crate::constants::MASKED_LOG_PROB;
use crate::error::ContractError;
use crate::view::CandidateIndex;
use crate::vocab::{Seat, Vocabulary};

/// The domain prefix of the policy sampling stream's hash input.
pub const POLICY_STREAM_DOMAIN: &[u8] = b"mtg-bots-policy-uniform-v1";
const UNIFORM_BITS: u32 = 53;
const DISCARDED_BITS: u32 = u64::BITS - UNIFORM_BITS;
const WORD_BYTES: usize = 8;

/// The uniform draw for one decision: the first 8 bytes of
/// `SHA-256(POLICY_STREAM_DOMAIN || policy_seed as u64 LE || seat code as u8
/// || game_step as u32 LE)` read big-endian, shifted right by 11 bits, and
/// divided by 2^53. A replay rebuilds every sample from the trajectory's
/// `policy_seed`, `seat` and `game_step` columns.
pub fn policy_uniform(policy_seed: u64, seat: Seat, game_step: u32) -> f64 {
    let mut hasher = Sha256::new();
    hasher.update(POLICY_STREAM_DOMAIN);
    hasher.update(policy_seed.to_le_bytes());
    hasher.update([seat.code()]);
    hasher.update(game_step.to_le_bytes());
    let digest = hasher.finalize();
    let word: [u8; WORD_BYTES] = digest[..WORD_BYTES]
        .try_into()
        .expect("a SHA-256 digest has 32 bytes");
    let bits = u64::from_be_bytes(word) >> DISCARDED_BITS;
    bits as f64 / (1u64 << UNIFORM_BITS) as f64
}

fn check_lengths(values: &[f32], legal: &[bool]) -> Result<(), ContractError> {
    if values.len() != legal.len() {
        return Err(ContractError::MaskLength {
            values: values.len(),
            mask: legal.len(),
        });
    }
    if !legal.contains(&true) {
        return Err(ContractError::NoLegalCandidate);
    }
    Ok(())
}

fn index(position: usize) -> Result<CandidateIndex, ContractError> {
    u16::try_from(position)
        .map(CandidateIndex)
        .map_err(|_| ContractError::TooManyCandidates {
            candidates: position,
        })
}

/// The log-softmax over the legal logits, with `MASKED_LOG_PROB` at the
/// masked ones. The sums run in f64 so Rust and Python round the same way.
pub fn masked_log_softmax(logits: &[f32], legal: &[bool]) -> Result<Vec<f32>, ContractError> {
    check_lengths(logits, legal)?;
    let legal_logits = || {
        logits
            .iter()
            .zip(legal)
            .filter(|(_, legal)| **legal)
            .map(|(logit, _)| f64::from(*logit))
    };
    let max = legal_logits().fold(f64::NEG_INFINITY, f64::max);
    let log_total = legal_logits()
        .map(|logit| (logit - max).exp())
        .sum::<f64>()
        .ln();
    Ok(logits
        .iter()
        .zip(legal)
        .map(|(logit, legal)| {
            if *legal {
                (f64::from(*logit) - max - log_total) as f32
            } else {
                MASKED_LOG_PROB
            }
        })
        .collect())
}

/// The first legal index whose running probability exceeds `uniform`, or the
/// last legal index when rounding leaves the total at or below it.
pub fn sample(
    log_probs: &[f32],
    legal: &[bool],
    uniform: f64,
) -> Result<CandidateIndex, ContractError> {
    check_lengths(log_probs, legal)?;
    if !(0.0..1.0).contains(&uniform) {
        return Err(ContractError::UniformOutOfRange { uniform });
    }
    let mut running = 0.0;
    let mut last_legal = 0;
    for (position, (log_prob, legal)) in log_probs.iter().zip(legal).enumerate() {
        if !legal {
            continue;
        }
        last_legal = position;
        running += f64::from(*log_prob).exp();
        if running > uniform {
            return index(position);
        }
    }
    index(last_legal)
}

/// The legal index with the largest log-probability, the lowest on a tie.
pub fn greedy(log_probs: &[f32], legal: &[bool]) -> Result<CandidateIndex, ContractError> {
    check_lengths(log_probs, legal)?;
    let best = log_probs
        .iter()
        .zip(legal)
        .enumerate()
        .filter(|(_, (_, legal))| **legal)
        .fold(
            None,
            |best: Option<(usize, f32)>, (position, (log_prob, _))| match best {
                Some((_, best_log_prob)) if best_log_prob >= *log_prob => best,
                _ => Some((position, *log_prob)),
            },
        );
    best.map_or(Err(ContractError::NoLegalCandidate), |(position, _)| {
        index(position)
    })
}
