"""The split of the GPU between the learner and the inference service."""

from __future__ import annotations

from typing import Final

import pytest

from mtg_ops.gpu_memory import (
    GPU_GIB,
    INFER_SESSIONS,
    MIB_PER_GIB,
    SPLIT,
    TRAINING_GPU,
    GpuBudget,
    gpu_budget,
    infer_flags,
    learner_flags,
    row_tokens_per_session,
)
from mtg_ops.stack import FLEETS, Fleet

A10G: Final = "g5.2xlarge"
L4: Final = "g6.2xlarge"
NO_GPU: Final = "c8g.4xlarge"
# 22.0 GiB less 3 GiB reserved and 10 GiB for the learner.
INFER_MIB: Final = 9216
LEARNER_MIB: Final = 10_240


def test_every_type_the_gpu_group_launches_has_a_memory_size() -> None:
    assert set(FLEETS[Fleet.GPU].instance_types) <= set(GPU_GIB)


def test_the_training_split_comes_from_the_smallest_gpu_in_the_group() -> None:
    assert GpuBudget(learner_mib=LEARNER_MIB, infer_mib=INFER_MIB) == TRAINING_GPU
    assert gpu_budget((A10G, L4)) == gpu_budget((L4,))


def test_both_budgets_and_the_reserve_fit_on_every_gpu_in_the_group() -> None:
    reserved_mib = SPLIT.reserved_gib * MIB_PER_GIB
    for name in FLEETS[Fleet.GPU].instance_types:
        total = TRAINING_GPU.learner_mib + TRAINING_GPU.infer_mib + reserved_mib
        assert total <= GPU_GIB[name] * MIB_PER_GIB, name


def test_a_larger_gpu_gives_the_extra_memory_to_the_inference_service() -> None:
    a10g = gpu_budget((A10G,))
    l4 = gpu_budget((L4,))
    assert a10g.learner_mib == l4.learner_mib
    assert a10g.infer_mib > l4.infer_mib


def test_a_type_without_a_gpu_size_is_refused() -> None:
    with pytest.raises(LookupError, match=NO_GPU):
        gpu_budget((L4, NO_GPU))


def test_each_process_gets_its_budget_as_one_flag() -> None:
    assert learner_flags(TRAINING_GPU) == ("--gpu-memory-mib", str(LEARNER_MIB))
    assert infer_flags(TRAINING_GPU) == (
        "--gpu-memory-mib",
        str(INFER_MIB),
        "--resident-sessions",
        str(INFER_SESSIONS.resident),
    )


FULL_ROW_TOKENS = 512


def test_every_resident_session_still_fits_a_full_row_of_tokens() -> None:
    assert row_tokens_per_session(TRAINING_GPU.infer_mib) >= FULL_ROW_TOKENS


def test_too_many_sessions_for_the_budget_are_refused() -> None:
    small = GpuBudget(learner_mib=TRAINING_GPU.learner_mib, infer_mib=FULL_ROW_TOKENS)
    with pytest.raises(ValueError, match="no room for one row"):
        infer_flags(small)
