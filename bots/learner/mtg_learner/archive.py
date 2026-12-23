"""Where a checkpoint is kept once the host's disk lets it go.

The GPU host pushes the checkpoint directory to `runs/<run-id>/checkpoints/` every 15 seconds
(`infra/lib/bots/host/mtg-bots-checkpoint-sync.sh`). A file counts as kept there only when S3
lists it under the same name with the same size, so a push that is still running or has failed
keeps the file on disk.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from typing import Final, Protocol

from mtg_learner.s3_store import SEPARATOR, S3Location

STATE_FILE: Final = "state.pt"


class Archive(Protocol):
    def holds(self, checkpoint_id: str, files: Mapping[str, int]) -> bool:
        """True when every file in `files`, by name and size in bytes, is kept elsewhere."""
        ...


class ObjectSizes(Protocol):
    def sizes(self, bucket: str, prefix: str) -> dict[str, int]:
        """The size of every object under `prefix`, by key."""
        ...


@dataclass(frozen=True)
class DiskOnly:
    """A run with no bucket. The disk is the only copy, so the store keeps every full checkpoint
    and lets a policy-only checkpoint go, since a later update replaces it."""

    def holds(self, checkpoint_id: str, files: Mapping[str, int]) -> bool:
        del checkpoint_id
        return STATE_FILE not in files


@dataclass(frozen=True)
class S3Archive:
    location: S3Location
    objects: ObjectSizes

    def holds(self, checkpoint_id: str, files: Mapping[str, int]) -> bool:
        prefix = f"{self.location.prefix}{checkpoint_id}{SEPARATOR}"
        listed = self.objects.sizes(self.location.bucket, prefix)
        kept = {key[len(prefix) :]: size for key, size in listed.items()}
        return bool(files) and all(kept.get(name) == size for name, size in files.items())
