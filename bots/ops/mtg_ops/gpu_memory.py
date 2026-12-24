"""How the learner and the inference service share the GPU of a training run.

Both processes run on the one GPU of the GPU group's instance, and the group can launch any type
in its list, so the split comes from the GPU with the least memory. Each process gets a budget it
holds itself to: the learner caps the PyTorch allocator, and the inference service caps the
ONNX Runtime arena of every session it holds. Neither allocator returns memory once it has grown,
so without a cap the first process to grow takes memory the other one needs later.

The learner's peak is a backward pass over `backward_tokens` (131,072) padded row-tokens. The run
config measures about 55 KB per row-token in bf16 for that, so about 6.7 GiB. The learner budget
of 10 GiB leaves room for the weights, the optimizer state, the update batch on the device and
the free blocks the allocator cannot reuse. `RESERVED_GIB` covers what neither allocator counts:
the CUDA context, cuBLAS and cuDNN workspaces and the compiled kernels of each process. The
inference service gets the rest.
"""

from __future__ import annotations

from dataclasses import dataclass
from types import MappingProxyType
from typing import Final

from mtg_ops.stack import FLEETS, Fleet

MIB_PER_GIB: Final = 1024
GPU_MEMORY_FLAG: Final = "--gpu-memory-mib"
RESIDENT_SESSIONS_FLAG: Final = "--resident-sessions"

# The memory CUDA reports for each GPU, in GiB. A g5 has an A10G, which reported 22.08 GiB in
# the run exp1-ppo. A g6 has an L4 with 24 GB, which is 22.35 GiB before the driver takes its
# share, so 22.0 is a floor for it.
GPU_GIB: Final = MappingProxyType(
    {
        "g5.2xlarge": 22.08,
        "g5.4xlarge": 22.08,
        "g6.2xlarge": 22.0,
        "g6.4xlarge": 22.0,
    }
)


@dataclass(frozen=True)
class _Split:
    reserved_gib: float = 3.0
    learner_gib: float = 10.0


SPLIT: Final = _Split()


@dataclass(frozen=True)
class _InferSessions:
    """How `mtg-bot infer` splits its budget, as `bots/bot/src/infer/memory.rs` does it."""

    # PPO actors ask for the latest checkpoint, the older ones their games started on, every
    # past-pool opponent and the two checkpoints a ladder plays. The past pool gains one entry
    # every 100,000 games, so it holds 9 by the end of a 1M-game step. At 8 resident sessions
    # the run exp1-ppo loaded and evicted 100 to 150 checkpoints a minute from 02:13Z on
    # 2026-12-24, when the pool reached 7.
    resident: int = 16
    transient: int = 2
    row_token_bytes: int = 64 * 1024
    arena_headroom: int = 2
    max_tokens: int = 512


INFER_SESSIONS: Final = _InferSessions()
BYTES_PER_MIB: Final = MIB_PER_GIB * MIB_PER_GIB


def row_tokens_per_session(infer_mib: int, sessions: _InferSessions = INFER_SESSIONS) -> int:
    """The padded row-tokens one model run may hold, as `SessionMemory::split` computes it."""
    arena_bytes = infer_mib * BYTES_PER_MIB // (sessions.resident + sessions.transient)
    return arena_bytes // (sessions.row_token_bytes * sessions.arena_headroom)


@dataclass(frozen=True)
class GpuBudget:
    learner_mib: int
    infer_mib: int


def gpu_budget(instance_types: tuple[str, ...]) -> GpuBudget:
    """The budgets on the smallest GPU that `instance_types` can launch."""
    missing = [name for name in instance_types if name not in GPU_GIB]
    if missing:
        raise LookupError(f"no GPU memory for {', '.join(missing)}")
    smallest = min(GPU_GIB[name] for name in instance_types)
    infer_gib = smallest - SPLIT.reserved_gib - SPLIT.learner_gib
    if infer_gib <= 0:
        raise ValueError(f"a GPU of {smallest} GiB leaves no memory for the inference service")
    return GpuBudget(
        learner_mib=int(SPLIT.learner_gib * MIB_PER_GIB),
        infer_mib=int(infer_gib * MIB_PER_GIB),
    )


TRAINING_GPU: Final = gpu_budget(FLEETS[Fleet.GPU].instance_types)


def learner_flags(budget: GpuBudget) -> tuple[str, ...]:
    return (GPU_MEMORY_FLAG, str(budget.learner_mib))


def infer_flags(budget: GpuBudget) -> tuple[str, ...]:
    if row_tokens_per_session(budget.infer_mib) < INFER_SESSIONS.max_tokens:
        raise ValueError(
            f"{budget.infer_mib} MiB over {INFER_SESSIONS.resident} resident sessions leaves no "
            f"room for one row of {INFER_SESSIONS.max_tokens} tokens"
        )
    return (
        GPU_MEMORY_FLAG,
        str(budget.infer_mib),
        RESIDENT_SESSIONS_FLAG,
        str(INFER_SESSIONS.resident),
    )
