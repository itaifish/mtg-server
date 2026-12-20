"""A checkpoint reads a card appended after it was trained as `<unknown>`, as in Rust."""

import numpy as np

from mtg_contract.columnar import Padded, clamp_cards
from mtg_contract.ids import UNKNOWN_CARD
from mtg_contract.spec import slot, spec

OLD_CARD = 10
NEW_CARD = 20
CHECKPOINT_ROWS = 15


def padded() -> Padded:
    constants = spec().constants
    tokens_cat = np.zeros((1, 2, constants.F_CAT), dtype=np.int64)
    card_slot = slot(spec().cat_slots, "card_id").start
    tokens_cat[0, :, card_slot] = [OLD_CARD, NEW_CARD]
    return Padded(
        tokens_cat=tokens_cat,
        tokens_num=np.zeros((1, 2, constants.F_NUM), dtype=np.float32),
        token_mask=np.ones((1, 2), dtype=np.bool_),
        cand_kind=np.ones((1, 2), dtype=np.int64),
        cand_card=np.array([[OLD_CARD, NEW_CARD]], dtype=np.int64),
        cand_part=np.zeros((1, 2), dtype=np.int64),
        cand_ref=np.zeros((1, 2, constants.CAND_REFS), dtype=np.int64),
        cand_num=np.zeros((1, 2, constants.CAND_NUM), dtype=np.float32),
        cand_mask=np.ones((1, 2), dtype=np.bool_),
    )


def test_a_card_past_the_checkpoint_rows_reads_as_unknown() -> None:
    clamped = clamp_cards(padded(), CHECKPOINT_ROWS)
    card_slot = slot(spec().cat_slots, "card_id").start
    assert clamped.tokens_cat[0, :, card_slot].tolist() == [OLD_CARD, UNKNOWN_CARD]
    assert clamped.cand_card.tolist() == [[OLD_CARD, UNKNOWN_CARD]]


def test_ids_inside_the_table_are_unchanged() -> None:
    original = padded()
    clamped = clamp_cards(original, NEW_CARD + 1)
    assert np.array_equal(clamped.tokens_cat, original.tokens_cat)
    assert np.array_equal(clamped.cand_card, original.cand_card)
