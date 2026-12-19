"""The parity sample of a checkpoint written before the learner has read any data.

A new PPO run publishes update 0 before the first shard arrives, and `mtg-bot infer` checks
every checkpoint against its `parity.arrow`. The rows therefore have to be observations the
contract accepts: a global token first, and candidates in canonical order.
"""

from __future__ import annotations

import numpy as np
from mtg_contract.batch import observations_to_batch
from mtg_contract.columnar import Padded, collate_batch
from mtg_contract.spec import slot, spec
from mtg_contract.tensors import (
    GLOBAL_TOKEN,
    LINK_SLOTS,
    TOKEN_TYPE,
    EncodedCandidate,
    ObsRow,
    Token,
)

CAND_KIND = "cand_kind"
NO_CARD = None
NO_REFS = (None, None)
PLACEHOLDER_DECK = 0


def _global_token(rng: np.random.Generator) -> Token:
    contract = spec()
    cat = [0] * contract.constants.F_CAT
    cat[slot(contract.cat_slots, TOKEN_TYPE).start] = contract.code(TOKEN_TYPE, GLOBAL_TOKEN)
    for name in LINK_SLOTS:
        cat[slot(contract.cat_slots, name).start] = contract.constants.NO_REF
    num = rng.normal(size=contract.constants.F_NUM)
    return Token(tuple(cat), tuple(float(value) for value in num))


def _candidates(rng: np.random.Generator, count: int) -> tuple[EncodedCandidate, ...]:
    contract = spec()
    kinds = rng.integers(1, len(contract.vocabularies[CAND_KIND].names), size=count)
    candidates = [
        EncodedCandidate(
            int(kind),
            NO_CARD,
            NO_REFS,
            tuple(float(value) for value in rng.normal(size=contract.constants.CAND_NUM)),
        )
        for kind in kinds
    ]
    return tuple(sorted(candidates, key=EncodedCandidate.canonical_key))


def placeholder_rows(rng: np.random.Generator, rows: int, max_cands: int) -> list[ObsRow]:
    """Rows with one global token and 1 to `max_cands` candidates, the first row at the most."""
    counts = rng.integers(1, max_cands + 1, size=rows)
    counts[0] = max_cands
    return [
        ObsRow(PLACEHOLDER_DECK, (_global_token(rng),), _candidates(rng, int(n))) for n in counts
    ]


def placeholder_sample(rng: np.random.Generator, rows: int, max_cands: int) -> Padded:
    return collate_batch(observations_to_batch(placeholder_rows(rng, rows, max_cands)))
