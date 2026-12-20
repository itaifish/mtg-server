use mtg_bots_contract::collate::{collate, Collated};
use mtg_bots_contract::constants::{cat_slot, CAND_REFS, F_CAT, REF_SHIFT};
use serde_json::json;

use crate::fixtures::{assert_fixture, golden_rows};

const COLLATE_FIXTURE: &str = "collate.json";

fn collated() -> Collated {
    collate(&golden_rows())
}

#[test]
fn padding_is_zero_and_masks_mark_real_entries() {
    let rows = golden_rows();
    let out = collated();
    assert_eq!(out.batch, rows.len());
    for (b, row) in rows.iter().enumerate() {
        for t in 0..out.tokens {
            let real = t < row.tokens().len();
            assert_eq!(out.token_mask[b * out.tokens + t], real);
            if !real {
                let start = (b * out.tokens + t) * F_CAT;
                assert!(out.tokens_cat[start..start + F_CAT]
                    .iter()
                    .all(|value| *value == 0));
            }
        }
        for c in 0..out.candidates {
            assert_eq!(
                out.cand_mask[b * out.candidates + c],
                c < row.candidates().len()
            );
        }
    }
}

#[test]
fn references_are_shifted_so_none_is_zero() {
    let rows = golden_rows();
    let out = collated();
    for (c, candidate) in rows[0].candidates().iter().enumerate() {
        for slot in 0..CAND_REFS {
            let expected = candidate.refs[slot].map_or(0, |index| i64::from(index.0) + REF_SHIFT);
            assert_eq!(out.cand_ref[c * CAND_REFS + slot], expected);
        }
    }
    assert_eq!(
        out.tokens_cat[cat_slot::LINK],
        0,
        "the global token links nothing"
    );
    assert!(out.cand_ref.iter().all(|value| *value >= 0));
}

/// Pins the collate of the golden rows. The Python collate must produce the
/// same arrays from the same rows.
#[test]
fn the_collate_of_the_golden_rows_matches_the_fixture() {
    let out = collated();
    let text = serde_json::to_string_pretty(&json!({
        "batch": out.batch,
        "tokens": out.tokens,
        "candidates": out.candidates,
        "tokens_cat": out.tokens_cat,
        "tokens_num": out.tokens_num,
        "token_mask": out.token_mask,
        "cand_kind": out.cand_kind,
        "cand_card": out.cand_card,
        "cand_part": out.cand_part,
        "cand_ref": out.cand_ref,
        "cand_num": out.cand_num,
        "cand_mask": out.cand_mask,
    }))
    .expect("serializes")
        + "\n";
    assert_fixture(COLLATE_FIXTURE, text.as_bytes());
}
