"""The cap on the GPU memory the learner's PyTorch allocator may hold.

The inference service shares the GPU, and neither process gets memory back from the other once
it is taken. With the cap, an update that needs more than its budget fails in the learner with
`torch.OutOfMemoryError` instead of taking memory the inference service needs.
"""

from __future__ import annotations

from typing import Final

import torch

BYTES_PER_MIB: Final = 1024 * 1024


def memory_fraction(budget_mib: int, total_bytes: int) -> float:
    """The share of the device that `budget_mib` is, as `set_per_process_memory_fraction` reads
    it."""
    if budget_mib <= 0:
        raise ValueError(f"a GPU memory budget of {budget_mib} MiB holds nothing")
    budget = budget_mib * BYTES_PER_MIB
    if budget > total_bytes:
        raise ValueError(
            f"a GPU memory budget of {budget_mib} MiB is more than the device's "
            f"{total_bytes // BYTES_PER_MIB} MiB"
        )
    return budget / total_bytes


def device_index(device: torch.device, current: int) -> int:
    """The index of `device`. `set_per_process_memory_fraction` refuses a device with no index,
    which is what `torch.device("cuda")` is, so a bare device means the current one."""
    return current if device.index is None else device.index


def cap_gpu_memory(device: torch.device, budget_mib: int) -> None:
    index = device_index(device, torch.cuda.current_device())
    total = torch.cuda.get_device_properties(index).total_memory
    torch.cuda.set_per_process_memory_fraction(memory_fraction(budget_mib, total), index)
