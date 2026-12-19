import json

import numpy as np
import torch
from mtg_contract.sampling import greedy
from mtg_contract.spec import CONTRACT_DIR

from mtg_learner.distributions import MASKED_LOG_PROB, entropy, masked_log_softmax

PROB_VECTORS = CONTRACT_DIR / "prob_vectors.json"
FLOAT32_ATOL = 1e-6


def _cases() -> list[dict[str, object]]:
    cases: list[dict[str, object]] = json.loads(PROB_VECTORS.read_text())["cases"]
    return cases


def test_masked_log_softmax_matches_the_contract_vectors() -> None:
    for case in _cases():
        logits = torch.tensor([case["logits"]], dtype=torch.float32)
        mask = torch.tensor([case["legal"]], dtype=torch.bool)
        ours = masked_log_softmax(logits, mask)[0].numpy()
        expected = np.asarray(case["log_probs"], dtype=np.float32)
        legal = np.asarray(case["legal"], dtype=np.bool_)
        np.testing.assert_allclose(
            ours[legal], expected[legal], atol=FLOAT32_ATOL, err_msg=str(case["name"])
        )
        assert (ours[~legal] == np.float32(MASKED_LOG_PROB)).all()
        assert greedy(ours.tolist(), legal.tolist()) == case["greedy"]


def test_masked_log_softmax_ignores_the_values_at_masked_positions() -> None:
    mask = torch.tensor([[True, False, True]])
    first = masked_log_softmax(torch.tensor([[1.0, 50.0, 2.0]]), mask)
    second = masked_log_softmax(torch.tensor([[1.0, -7.0, 2.0]]), mask)
    torch.testing.assert_close(first, second)


def test_entropy_is_zero_for_one_legal_candidate_and_log_n_for_uniform() -> None:
    mask = torch.tensor([[True, False, False], [True, True, True]])
    log_probs = masked_log_softmax(torch.zeros(2, 3), mask)
    values = entropy(log_probs, mask)
    torch.testing.assert_close(values, torch.tensor([0.0, float(np.log(3))]))
