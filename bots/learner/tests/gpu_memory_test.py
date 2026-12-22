"""The learner's GPU memory budget as a share of the device."""

import pytest
import torch

from mtg_learner.gpu_memory import BYTES_PER_MIB, device_index, memory_fraction

# An A10G as PyTorch reports it, 22.08 GiB.
A10G_BYTES = 23_708_319_744
LEARNER_MIB = 10_240
TOO_MUCH_MIB = 30_000


def test_the_budget_becomes_its_share_of_the_device() -> None:
    fraction = memory_fraction(LEARNER_MIB, A10G_BYTES)
    assert fraction * A10G_BYTES == pytest.approx(LEARNER_MIB * BYTES_PER_MIB)
    assert 0 < fraction < 1


def test_a_budget_larger_than_the_device_is_refused() -> None:
    with pytest.raises(ValueError, match="more than the device"):
        memory_fraction(TOO_MUCH_MIB, A10G_BYTES)


def test_an_empty_budget_is_refused() -> None:
    with pytest.raises(ValueError, match="holds nothing"):
        memory_fraction(0, A10G_BYTES)


CURRENT_DEVICE = 3
NAMED_DEVICE = 1


def test_a_device_with_no_index_resolves_to_the_current_device() -> None:
    assert device_index(torch.device("cuda"), CURRENT_DEVICE) == CURRENT_DEVICE


def test_a_device_with_an_index_keeps_it() -> None:
    assert device_index(torch.device("cuda", NAMED_DEVICE), CURRENT_DEVICE) == NAMED_DEVICE
