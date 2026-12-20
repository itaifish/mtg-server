//! A checkpoint reads a card appended to the table after it was trained as
//! `<unknown>`, in every token's `card_id` slot and in `cand_card`, and a
//! part appended after it was trained as `PartId::UNKNOWN` in `cand_part`.

use std::borrow::Cow;

use mtg_bots_contract::collate::{collate, CheckpointRows, Collated};
use mtg_bots_contract::constants::{cat_slot, F_CAT};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::RevealedCards;
use mtg_bots_contract::parts::PartId;
use mtg_bots_contract::view::Place;
use mtg_bots_contract::vocab::Seat;

use crate::views::{encoded, object, view, yes_no};

const OLD_CARD: CardId = CardId(10);
const NEW_CARD: CardId = CardId(20);
/// The checkpoint's table ends between the two cards.
const CHECKPOINT_ROWS: usize = 15;
const OLD_PART: PartId = PartId(4);
const NEW_PART: PartId = PartId(9);
/// The checkpoint's part table ends between the two parts.
const CHECKPOINT_PARTS: usize = 6;
/// A part table that holds every part of the batch.
const EVERY_PART: usize = 100;

fn batch() -> Collated {
    let objects = vec![
        object(1, OLD_CARD, Seat::Play, Place::Hand),
        object(2, NEW_CARD, Seat::Play, Place::Hand),
    ];
    let row = encoded(
        &view(objects, Default::default(), RevealedCards::default()),
        yes_no(),
    );
    collate(&[row])
}

fn token_cards(cards: &[i64]) -> Vec<i64> {
    cards
        .iter()
        .skip(cat_slot::CARD_ID)
        .step_by(F_CAT)
        .copied()
        .collect()
}

#[test]
fn a_card_past_the_checkpoint_rows_reads_as_unknown() {
    let inputs = batch();
    let clamped = inputs.clamp(CheckpointRows {
        cards: CHECKPOINT_ROWS,
        parts: EVERY_PART,
    });
    assert!(matches!(clamped, Cow::Owned(_)));
    let cards = token_cards(&clamped.tokens_cat);
    assert!(cards.contains(&i64::from(OLD_CARD.0)));
    assert!(!cards.contains(&i64::from(NEW_CARD.0)));
    assert!(cards.contains(&i64::from(CardId::UNKNOWN.0)));
    assert_eq!(clamped.tokens_num, inputs.tokens_num);
}

#[test]
fn inputs_inside_the_table_are_borrowed_unchanged() {
    let inputs = batch();
    let rows = usize::try_from(NEW_CARD.0).expect("small") + 1;
    let clamped = inputs.clamp(CheckpointRows {
        cards: rows,
        parts: EVERY_PART,
    });
    assert!(matches!(clamped, Cow::Borrowed(_)));
}

#[test]
fn a_part_past_the_checkpoint_rows_reads_as_unknown() {
    let mut inputs = batch();
    inputs.cand_part = vec![i64::from(OLD_PART.0), i64::from(NEW_PART.0)];
    let rows = usize::try_from(NEW_CARD.0).expect("small") + 1;
    let clamped = inputs.clamp(CheckpointRows {
        cards: rows,
        parts: CHECKPOINT_PARTS,
    });
    assert_eq!(
        clamped.cand_part,
        [i64::from(OLD_PART.0), i64::from(PartId::UNKNOWN.0)]
    );
    assert_eq!(clamped.tokens_cat, inputs.tokens_cat);
}
