"""Random padded batches that respect the contract's code ranges, for tests and benchmarks."""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np
from mtg_contract.columnar import Padded
from mtg_contract.parts import part_table
from mtg_contract.spec import spec

from mtg_learner.layout import TokenLayout, token_layout


@dataclass(frozen=True)
class Shape:
    batch: int
    max_tokens: int
    max_cands: int
    min_cands: int = 2


def random_padded(
    rng: np.random.Generator, shape: Shape, layout: TokenLayout | None = None
) -> Padded:
    """Rows with random token and candidate counts up to the shape's maxima."""
    layout = layout or token_layout()
    constants = spec().constants
    size = shape.batch
    token_counts = rng.integers(1, shape.max_tokens + 1, size=size)
    token_counts[0] = shape.max_tokens
    cand_counts = rng.integers(shape.min_cands, shape.max_cands + 1, size=size)
    cand_counts[0] = shape.max_cands
    token_mask = np.arange(shape.max_tokens)[None, :] < token_counts[:, None]
    cand_mask = np.arange(shape.max_cands)[None, :] < cand_counts[:, None]

    cat = np.zeros((size, shape.max_tokens, constants.F_CAT), dtype=np.int64)
    offsets = (*layout.vocabulary_offsets, layout.vocabulary_rows)
    for index, column in enumerate(layout.vocabulary_columns):
        capacity = offsets[index + 1] - offsets[index]
        cat[:, :, column] = rng.integers(0, capacity, size=(size, shape.max_tokens))
    cat[:, :, layout.card_column] = rng.integers(0, layout.card_rows, size=(size, shape.max_tokens))
    for column in layout.pointer_columns:
        cat[:, :, column] = rng.integers(
            0, token_counts[:, None] + 1, size=(size, shape.max_tokens)
        )
    cat *= token_mask[:, :, None]

    refs = rng.integers(0, token_counts[:, None, None] + 1, size=(size, shape.max_cands, 2))
    cand_kind = rng.integers(1, layout.cand_kind_rows, size=(size, shape.max_cands))
    cand_card = rng.integers(0, layout.card_rows, size=(size, shape.max_cands))
    cand_part = rng.integers(0, len(part_table().rows), size=(size, shape.max_cands))
    tokens_num = rng.normal(size=(size, shape.max_tokens, constants.F_NUM)).astype(np.float32)
    cand_num = rng.normal(size=(size, shape.max_cands, constants.CAND_NUM)).astype(np.float32)
    return Padded(
        tokens_cat=cat,
        tokens_num=tokens_num * token_mask[:, :, None],
        token_mask=token_mask,
        cand_kind=cand_kind * cand_mask,
        cand_card=cand_card * cand_mask,
        cand_part=cand_part * cand_mask,
        cand_ref=refs * cand_mask[:, :, None],
        cand_num=cand_num * cand_mask[:, :, None],
        cand_mask=cand_mask,
    )
