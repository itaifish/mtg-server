"""Which checkpoint directories stay on the host's disk.

On a host that pushes its checkpoints to S3, S3 holds every checkpoint and the disk holds a
bounded working set. Only the learner and the inference service on the same host read the
disk:

- The learner resumes from `resume.json`, which names a full checkpoint, and reads `state.pt`.
- The inference service loads `latest.json` and any checkpoint an actor or a ladder names, which
  is the latest one, a past-pool entry, or an earlier ladder target. It fetches a checkpoint the
  disk no longer holds from S3, and reads only `policy.onnx` and `parity.arrow`.

So the disk keeps `state.pt` for the resume point and the newest `Retention.states` full
checkpoints, and the policy files for the latest checkpoint, every tag, the newest
`Retention.past_pool` past-pool entries and the newest `Retention.recent` checkpoints. A full
checkpoint is about 145 MB, of which `state.pt` is about 100 MB, so the working set stays near
2 GB however long the run is.
"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from enum import StrEnum
from typing import Final


@dataclass(frozen=True)
class Retention:
    states: int
    recent: int
    past_pool: int

    def __post_init__(self) -> None:
        for name, count in vars(self).items():
            if count < 1:
                raise ValueError(f"Retention.{name} must be at least 1, not {count}")

    @property
    def max_states(self) -> int:
        """The most directories that keep `state.pt`: the resume point and the newest full ones."""
        return self.states + 1

    def max_directories(self, tags: int) -> int:
        """The most directories the disk keeps for a run with `tags` tag names."""
        return self.max_states + 1 + tags + self.past_pool + self.recent


RETENTION: Final = Retention(states=2, recent=16, past_pool=16)


class Prune(StrEnum):
    """`DROP_STATE` deletes `state.pt` and keeps the policy files.
    `REMOVE` deletes the directory."""

    DROP_STATE = "drop-state"
    REMOVE = "remove"


@dataclass(frozen=True)
class OnDisk:
    checkpoint_id: str
    update: int
    full: bool


@dataclass(frozen=True)
class Pins:
    """The checkpoints the run's pointer files name. `past_pool` is oldest first."""

    latest: str | None
    resume: str | None
    tags: frozenset[str]
    past_pool: tuple[str, ...]


def _named(checkpoint_id: str | None) -> set[str]:
    return set() if checkpoint_id is None else {checkpoint_id}


def _newest(checkpoints: Iterable[OnDisk], count: int) -> set[str]:
    ordered = sorted(checkpoints, key=lambda checkpoint: checkpoint.update)
    return {checkpoint.checkpoint_id for checkpoint in ordered[-count:]}


def prune_plan(
    on_disk: Sequence[OnDisk], pins: Pins, retention: Retention = RETENTION
) -> dict[str, Prune]:
    """What to delete from each directory outside the working set. The caller deletes only what
    S3 already holds."""
    states = _newest((checkpoint for checkpoint in on_disk if checkpoint.full), retention.states)
    states |= _named(pins.resume)
    policies = states | _named(pins.latest) | pins.tags
    policies |= set(pins.past_pool[-retention.past_pool :])
    policies |= _newest(on_disk, retention.recent)
    plan: dict[str, Prune] = {}
    for checkpoint in on_disk:
        if checkpoint.checkpoint_id not in policies:
            plan[checkpoint.checkpoint_id] = Prune.REMOVE
        elif checkpoint.full and checkpoint.checkpoint_id not in states:
            plan[checkpoint.checkpoint_id] = Prune.DROP_STATE
    return plan
