import numpy as np
from mtg_contract.batch import batch_to_observations, observations_to_batch

from mtg_learner.placeholder import placeholder_rows, placeholder_sample

ROWS = 8
CANDS = 6


def test_placeholder_rows_survive_the_contract_checks_of_an_arrow_round_trip() -> None:
    rows = placeholder_rows(np.random.default_rng(0), ROWS, CANDS)
    assert batch_to_observations(observations_to_batch(rows)) == rows
    assert len(rows[0].candidates) == CANDS
    assert all(1 <= len(row.candidates) <= CANDS for row in rows)


def test_the_placeholder_sample_pads_to_its_largest_row() -> None:
    sample = placeholder_sample(np.random.default_rng(1), ROWS, CANDS)
    assert sample.cand_mask.shape == (ROWS, CANDS)
    assert sample.token_mask.all()
