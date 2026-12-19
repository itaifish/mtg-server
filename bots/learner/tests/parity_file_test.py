from dataclasses import fields
from pathlib import Path

import numpy as np
import pyarrow as pa
from conftest import SMALL_MODEL, TOY
from mtg_contract.batch import batch_to_observations, observations_to_batch
from mtg_contract.columnar import Padded, collate_batch
from mtg_contract.names import ParityColumn
from mtg_contract.schema import parity_schema
from pyarrow import ipc

from mtg_learner.model import PolicyNet
from mtg_learner.parity import torch_outputs
from mtg_learner.parity_file import padded_rows, write_parity_file
from mtg_learner.placeholder import placeholder_sample
from mtg_learner.toy import observation

ROWS = 5
CANDS = 4


def _assert_same(first: Padded, second: Padded) -> None:
    for field in fields(Padded):
        np.testing.assert_array_equal(getattr(first, field.name), getattr(second, field.name))


def test_rows_read_back_from_a_padded_batch_collate_to_the_same_inputs() -> None:
    rows = [observation(TOY, step, good) for step, good in ((0, 1), (1, 3), (2, 0))]
    padded = collate_batch(observations_to_batch(rows))
    assert padded_rows(padded) == rows
    _assert_same(collate_batch(observations_to_batch(padded_rows(padded))), padded)


def test_the_parity_file_holds_the_torch_outputs_of_every_real_candidate(tmp_path: Path) -> None:
    model = PolicyNet(SMALL_MODEL)
    sample = placeholder_sample(np.random.default_rng(3), ROWS, CANDS)
    path = tmp_path / "parity.arrow"
    write_parity_file(path, model, sample)

    batch = pa.Table.from_batches(list(ipc.open_stream(pa.memory_map(str(path))))).to_batches()[0]
    assert batch.schema.equals(parity_schema())
    _assert_same(collate_batch(batch), sample)
    assert batch_to_observations(batch) == padded_rows(sample)
    logits, values = torch_outputs(model, sample)
    stored = batch.column(ParityColumn.LOGITS).to_pylist()
    for row in range(ROWS):
        legal = logits[row][sample.cand_mask[row]]
        np.testing.assert_array_equal(np.asarray(stored[row], dtype=np.float32), legal)
    np.testing.assert_array_equal(
        batch.column(ParityColumn.EXPECTED_VALUE).to_numpy(), values.astype(np.float32)
    )
