"""Learner progress from the checkpoints the GPU host pushes to S3 every 15 minutes."""

from __future__ import annotations

import json
from dataclasses import dataclass
from typing import Final

from mtg_ops.cloud import Cloud
from mtg_ops.steps import PATHS, Tag


@dataclass(frozen=True)
class _PointerFiles:
    latest: str = "latest.json"
    # The newest full checkpoint. The learner never prunes a full checkpoint, so the inference
    # service can still load it after newer checkpoints replace `latest.json`.
    resume: str = "resume.json"
    manifest: str = "manifest.json"


POINTERS: Final = _PointerFiles()


@dataclass(frozen=True)
class CheckpointSummary:
    """The counts a checkpoint's `manifest.json` records."""

    checkpoint_id: str
    update: int
    games: int
    decisions: int


def tag_checkpoint(cloud: Cloud, run_id: str, tag: Tag) -> str | None:
    """The checkpoint id a tag pointer names, or None before the learner writes the tag."""
    raw = cloud.read_object(f"{PATHS.s3_checkpoints(run_id)}/tags/{tag}.json")
    return None if raw is None else str(json.loads(raw)["checkpoint_id"])


def pointed_checkpoint(cloud: Cloud, run_id: str, pointer: str) -> str | None:
    """The checkpoint id a pointer file such as `latest.json` names, or None without one."""
    raw = cloud.read_object(f"{PATHS.s3_checkpoints(run_id)}/{pointer}")
    return None if raw is None else str(json.loads(raw)["checkpoint_id"])


def checkpoint_summary(cloud: Cloud, run_id: str, checkpoint_id: str) -> CheckpointSummary | None:
    """A checkpoint's counts, or None when its manifest is not in S3 yet."""
    manifest = cloud.read_object(
        f"{PATHS.s3_checkpoints(run_id)}/{checkpoint_id}/{POINTERS.manifest}"
    )
    if manifest is None:
        return None
    raw = json.loads(manifest)
    return CheckpointSummary(
        checkpoint_id=checkpoint_id,
        update=int(raw["policy_version"]),
        games=int(raw["games"]),
        decisions=int(raw["decisions"]),
    )


def latest_summary(cloud: Cloud, run_id: str) -> CheckpointSummary | None:
    """The newest published checkpoint's counts, or None before the first one."""
    checkpoint_id = pointed_checkpoint(cloud, run_id, POINTERS.latest)
    return None if checkpoint_id is None else checkpoint_summary(cloud, run_id, checkpoint_id)


def accepted_games(cloud: Cloud, run_id: str) -> int | None:
    """The games the newest published checkpoint was trained on, or None before the first one."""
    summary = latest_summary(cloud, run_id)
    return None if summary is None else summary.games
