"""`parity.arrow`, the parity rows `mtg-bot infer` checks a checkpoint against before it serves.

The file is an Arrow IPC stream with the parity schema of `schema.json`: the observation columns
of each sample row, the PyTorch logits of the row's real candidates, and the PyTorch value.
"""

from __future__ import annotations

from pathlib import Path
from typing import Any

import numpy as np
import pyarrow as pa
from mtg_contract.batch import observations_to_batch
from mtg_contract.columnar import Floats, Ints, Padded
from mtg_contract.names import ParityColumn
from mtg_contract.schema import parity_schema
from mtg_contract.spec import slot, spec
from mtg_contract.tensors import LINK_SLOTS, EncodedCandidate, ObsRow, Token
from pyarrow import ipc
from torch import nn

from mtg_learner.parity import torch_outputs

PARITY_FILE = "parity.arrow"


def _token(cat: Ints, num: Floats) -> Token:
    raw = cat.astype(np.int64)
    for name in LINK_SLOTS:
        raw[slot(spec().cat_slots, name).start] -= spec().constants.REF_SHIFT
    return Token(tuple(int(value) for value in raw), tuple(float(value) for value in num))


def _ref(code: int) -> int | None:
    raw = code - spec().constants.REF_SHIFT
    return None if raw == spec().constants.NO_REF else raw


def _candidate(kind: int, card: int, part: int, refs: Ints, num: Floats) -> EncodedCandidate:
    first, second = (_ref(int(code)) for code in refs)
    return EncodedCandidate(
        kind,
        None if card == 0 else int(card),
        (first, second),
        tuple(float(value) for value in num),
        part=part,
    )


def padded_rows(padded: Padded) -> list[ObsRow]:
    """The observation rows of a padded batch, undoing the shifts `collate_batch` applies.

    `collate_batch` maps an out-of-range card code to the unknown card, so a row read back here
    collates to the same inputs the network saw.
    """
    rows = []
    for row in range(len(padded.cand_mask)):
        tokens = int(padded.token_mask[row].sum())
        cands = int(padded.cand_mask[row].sum())
        rows.append(
            ObsRow(
                tuple(
                    _token(padded.tokens_cat[row, t], padded.tokens_num[row, t])
                    for t in range(tokens)
                ),
                tuple(
                    _candidate(
                        int(padded.cand_kind[row, c]),
                        int(padded.cand_card[row, c]),
                        int(padded.cand_part[row, c]),
                        padded.cand_ref[row, c],
                        padded.cand_num[row, c],
                    )
                    for c in range(cands)
                ),
            )
        )
    return rows


def parity_batch(model: nn.Module, sample: Padded) -> pa.RecordBatch:
    logits, values = torch_outputs(model, sample)
    observations = observations_to_batch(padded_rows(sample))
    legal = [row[mask].tolist() for row, mask in zip(logits, sample.cand_mask, strict=True)]
    schema = parity_schema()
    extra: dict[str, pa.Array[Any]] = {
        ParityColumn.LOGITS: pa.array(legal, type=schema.field(ParityColumn.LOGITS).type),
        ParityColumn.EXPECTED_VALUE: pa.array(
            values.astype(np.float32), type=schema.field(ParityColumn.EXPECTED_VALUE).type
        ),
    }
    columns = [extra[name] if name in extra else observations.column(name) for name in schema.names]
    return pa.RecordBatch.from_arrays(columns, schema=schema)


def write_parity_file(path: Path, model: nn.Module, sample: Padded) -> None:
    batch = parity_batch(model, sample)
    with ipc.new_stream(str(path), batch.schema) as writer:
        writer.write_batch(batch)
