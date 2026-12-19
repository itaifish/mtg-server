import json
from typing import Any

import pytest

from mtg_contract.sampling import greedy, masked_log_softmax, policy_uniform, sample
from mtg_contract.spec import CONTRACT_DIR, spec

VECTORS: dict[str, Any] = json.loads((CONTRACT_DIR / "prob_vectors.json").read_text())
CASES: list[dict[str, Any]] = VECTORS["cases"]
NAMES = [case["name"] for case in CASES]


@pytest.mark.parametrize("case", CASES, ids=NAMES)
def test_log_probs_match_the_shared_vectors(case: dict[str, Any]) -> None:
    assert masked_log_softmax(case["logits"], case["legal"]) == case["log_probs"]


@pytest.mark.parametrize("case", CASES, ids=NAMES)
def test_actions_match_the_shared_vectors(case: dict[str, Any]) -> None:
    assert greedy(case["log_probs"], case["legal"]) == case["greedy"]
    for entry in case["samples"]:
        assert sample(case["log_probs"], case["legal"], entry["uniform"]) == entry["action"]


def test_policy_uniforms_match_the_shared_vectors() -> None:
    for entry in VECTORS["uniforms"]:
        seat = spec().code("seat", entry["seat"])
        uniform = policy_uniform(entry["policy_seed"], seat, entry["game_step"])
        assert uniform == entry["uniform"]
        assert 0.0 <= uniform < 1.0


def test_a_draw_outside_the_unit_interval_fails() -> None:
    with pytest.raises(ValueError, match="outside"):
        sample([0.0], [True], 1.0)


def test_an_all_masked_row_fails() -> None:
    with pytest.raises(ValueError, match="no candidate is legal"):
        masked_log_softmax([0.0, 1.0], [False, False])
