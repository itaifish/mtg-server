"""Learner progress from the checkpoints the GPU host pushes to S3 every 15 minutes."""

from __future__ import annotations

import json

from mtg_ops.cloud import Cloud
from mtg_ops.steps import PATHS, Tag


def tag_checkpoint(cloud: Cloud, run_id: str, tag: Tag) -> str | None:
    """The checkpoint id a tag pointer names, or None before the learner writes the tag."""
    raw = cloud.read_object(f"{PATHS.s3_checkpoints(run_id)}/tags/{tag}.json")
    return None if raw is None else str(json.loads(raw)["checkpoint_id"])


def accepted_games(cloud: Cloud, run_id: str) -> int | None:
    """The games the newest published checkpoint was trained on, or None before the first one."""
    pointer = cloud.read_object(f"{PATHS.s3_checkpoints(run_id)}/latest.json")
    if pointer is None:
        return None
    checkpoint_id = str(json.loads(pointer)["checkpoint_id"])
    manifest = cloud.read_object(f"{PATHS.s3_checkpoints(run_id)}/{checkpoint_id}/manifest.json")
    if manifest is None:
        return None
    return int(json.loads(manifest)["games"])
