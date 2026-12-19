//! Padded ONNX inputs from observation rows, as `schema.json` names them.
//! The learner's Python collate in `mtg_contract.columnar` produces the
//! same arrays, and `fixtures/collate.json` pins both.
//!
//! The rules:
//! 1. `T` is the largest token count in the batch and `C` the largest
//!    candidate count.
//! 2. A mask is true for a real token or candidate and false for padding.
//! 3. Every padded position holds 0, or 0.0, or false.
//! 4. Token references, in `cand_ref` and in the `link` and `link_second`
//!    slots, are shifted up by `REF_SHIFT`, so 0 means "no reference" and
//!    token `k` is `k + 1`. ONNX `Gather` reads index -1 as the last token,
//!    so an unshifted `NO_REF` would read a real token.
//! 5. A card id at or above `CARD_CAPACITY` becomes `<unknown>`.

use crate::constants::{cat_slot, CAND_NUM, CAND_REFS, CARD_CAPACITY, F_CAT, F_NUM, REF_SHIFT};
use crate::ids::CardId;
use crate::tensors::{ObsRow, TokenIndex};
use crate::vocab::Vocabulary;

const REF_SLOTS: [usize; 2] = [cat_slot::LINK, cat_slot::LINK_SECOND];

/// The ONNX inputs of one batch, row-major and flattened.
#[derive(Debug, Clone, PartialEq)]
pub struct Collated {
    pub batch: usize,
    pub tokens: usize,
    pub candidates: usize,
    pub tokens_cat: Vec<i64>,
    pub tokens_num: Vec<f32>,
    pub token_mask: Vec<bool>,
    pub cand_kind: Vec<i64>,
    pub cand_card: Vec<i64>,
    pub cand_ref: Vec<i64>,
    pub cand_num: Vec<f32>,
    pub cand_mask: Vec<bool>,
    pub deck_id: Vec<i64>,
}

fn card_input(code: i64) -> i64 {
    if (0..i64::try_from(CARD_CAPACITY).expect("CARD_CAPACITY fits an i64")).contains(&code) {
        code
    } else {
        i64::from(CardId::UNKNOWN.0)
    }
}

pub fn collate(rows: &[ObsRow]) -> Collated {
    let tokens = rows
        .iter()
        .map(|row| row.tokens().len())
        .max()
        .unwrap_or_default();
    let candidates = rows
        .iter()
        .map(|row| row.candidates().len())
        .max()
        .unwrap_or_default();
    let batch = rows.len();
    let mut out = Collated {
        batch,
        tokens,
        candidates,
        tokens_cat: vec![0; batch * tokens * F_CAT],
        tokens_num: vec![0.0; batch * tokens * F_NUM],
        token_mask: vec![false; batch * tokens],
        cand_kind: vec![0; batch * candidates],
        cand_card: vec![0; batch * candidates],
        cand_ref: vec![0; batch * candidates * CAND_REFS],
        cand_num: vec![0.0; batch * candidates * CAND_NUM],
        cand_mask: vec![false; batch * candidates],
        deck_id: rows.iter().map(|row| i64::from(row.deck().0)).collect(),
    };
    for (b, row) in rows.iter().enumerate() {
        for (t, token) in row.tokens().iter().enumerate() {
            let position = b * tokens + t;
            out.token_mask[position] = true;
            let cat = &mut out.tokens_cat[position * F_CAT..(position + 1) * F_CAT];
            for (slot, value) in token.cat.iter().enumerate() {
                cat[slot] = i64::from(*value);
            }
            for slot in REF_SLOTS {
                cat[slot] += REF_SHIFT;
            }
            cat[cat_slot::CARD_ID] = card_input(cat[cat_slot::CARD_ID]);
            out.tokens_num[position * F_NUM..(position + 1) * F_NUM].copy_from_slice(&token.num);
        }
        for (c, candidate) in row.candidates().iter().enumerate() {
            let position = b * candidates + c;
            out.cand_mask[position] = true;
            out.cand_kind[position] = i64::from(candidate.kind.code());
            out.cand_card[position] = card_input(i64::from(candidate.card_code()));
            for (slot, reference) in candidate.refs.iter().enumerate() {
                out.cand_ref[position * CAND_REFS + slot] =
                    i64::from(TokenIndex::code(*reference)) + REF_SHIFT;
            }
            out.cand_num[position * CAND_NUM..(position + 1) * CAND_NUM]
                .copy_from_slice(&candidate.num);
        }
    }
    out
}
