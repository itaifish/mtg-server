"""Checkpoint directories under `runs/<run-id>/checkpoints/`.

Layout, written in this order:

1. `<checkpoint-id>/policy.onnx`, `parity.arrow` and `cursor.json`, plus `state.pt` in a full
   checkpoint, staged and renamed into place.
2. Parity runs on the renamed directory.
3. `<checkpoint-id>/manifest.json`, with each file's SHA-256 and the parity results.
4. If parity passed: `tags/<tag>.json` for each tag, `past_pool.json`, `resume.json` for a full
   checkpoint, then `latest.json`.

A reader that follows `latest.json` therefore only sees complete checkpoints that passed parity.
`latest.json` names the newest policy, which actors need after every update to stay within the
lag limit. `resume.json` names the newest full checkpoint, which also holds the optimizer
state. A policy-only checkpoint is about 19 MB, so the store keeps the newest few and prunes
older ones that no tag, past-pool entry or `resume.json` names.
"""

from __future__ import annotations

import json
import os
import shutil
from dataclasses import asdict, dataclass
from datetime import UTC, datetime
from enum import StrEnum
from pathlib import Path
from typing import Any

import torch
from mtg_contract.columnar import Padded
from mtg_contract.episode import CheckpointId
from mtg_contract.spec import SCHEMA_PATH, spec
from mtg_contract.version import ENCODER_VERSION, SCHEMA_VERSION, local_spec_sha256
from torch import nn

from mtg_learner.config import RunConfig
from mtg_learner.cursor import ShardCursor
from mtg_learner.export import export_onnx, model_stamp
from mtg_learner.model import PolicyNet
from mtg_learner.parity import POLICY_FILE, AllParity, ParityResult, file_sha256
from mtg_learner.parity_file import PARITY_FILE, write_parity_file
from mtg_learner.trained_features import TrainedFeatures

CHECKPOINTS = "checkpoints"
STATE_FILE = "state.pt"
CURSOR_FILE = "cursor.json"
MANIFEST_FILE = "manifest.json"
LATEST_FILE = "latest.json"
RESUME_FILE = "resume.json"
PAST_POOL_FILE = "past_pool.json"
TAGS_DIR = "tags"
STAGING_PREFIX = "."
STAGING_SUFFIX = ".staging"
ORPHAN_SUFFIX = ".orphan-"
IMAGE_DIGEST_VAR = "MTG_BOTS_IMAGE_DIGEST"
TIME_FORMAT = "%Y%m%dT%H%M%SZ"
TEMP_SUFFIX = ".tmp"
POLICY_FILES = (POLICY_FILE, PARITY_FILE, CURSOR_FILE)
KEEP_POLICY_ONLY = 16


class Stage(StrEnum):
    CLONING = "bc"
    PPO = "ppo"


class StateKey(StrEnum):
    MODEL = "model"
    OPTIMIZER = "optimizer"
    PROGRESS = "progress"
    CONFIG = "config"
    TORCH_RNG = "torch_rng"
    FEATURES = "features"


@dataclass(frozen=True)
class Progress:
    """Where a run stands. `update` is the checkpoint's `policy_version`."""

    stage: Stage
    update: int
    games: int
    decisions: int
    parent: str | None

    def to_dict(self) -> dict[str, Any]:
        return asdict(self) | {"stage": self.stage.value}

    @classmethod
    def from_dict(cls, raw: dict[str, Any]) -> Progress:
        return cls(
            Stage(raw["stage"]), raw["update"], raw["games"], raw["decisions"], raw["parent"]
        )


@dataclass(frozen=True)
class Latest:
    checkpoint_id: str
    policy_version: int

    def to_json(self) -> str:
        return json.dumps(asdict(self), sort_keys=True)

    @classmethod
    def from_json(cls, text: str) -> Latest:
        raw = json.loads(text)
        return cls(raw["checkpoint_id"], int(raw["policy_version"]))


@dataclass(frozen=True)
class Snapshot:
    model: nn.Module
    optimizer: torch.optim.Optimizer
    progress: Progress
    cursor: ShardCursor
    config: RunConfig
    engine_commit: str | None
    tags: tuple[str, ...]
    past_pool: bool
    full: bool

    @property
    def files(self) -> tuple[str, ...]:
        return (STATE_FILE, *POLICY_FILES) if self.full else POLICY_FILES


@dataclass(frozen=True)
class Written:
    checkpoint_id: str
    update: int
    full: bool
    path: Path
    parity: tuple[ParityResult, ...]

    @property
    def published(self) -> bool:
        return all(result.passed for result in self.parity)


@dataclass(frozen=True)
class Restored:
    checkpoint_id: str
    state: dict[str, Any]
    cursor: ShardCursor

    @property
    def progress(self) -> Progress:
        return Progress.from_dict(self.state[StateKey.PROGRESS])


def write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + TEMP_SUFFIX)
    with temp.open("w") as handle:
        handle.write(text)
        handle.flush()
        os.fsync(handle.fileno())
    os.replace(temp, path)


def _now() -> str:
    return datetime.now(UTC).strftime(TIME_FORMAT)


def _is_checkpoint(path: Path, run_id: str) -> bool:
    try:
        checkpoint = CheckpointId.parse(path.name)
    except ValueError:
        return False
    return path.is_dir() and checkpoint.run_id == run_id


def _raw_module(model: nn.Module) -> nn.Module:
    raw: nn.Module = getattr(model, "_orig_mod", model)
    return raw


def _policy_net(model: nn.Module) -> PolicyNet:
    raw = _raw_module(model)
    if not isinstance(raw, PolicyNet):
        raise TypeError(f"cannot checkpoint a {type(raw).__name__}")
    return raw


class CheckpointStore:
    def __init__(self, run_dir: Path, run_id: str) -> None:
        self.run_id = run_id
        self.root = run_dir / CHECKPOINTS

    def path(self, checkpoint_id: str) -> Path:
        return self.root / checkpoint_id

    def latest(self) -> Latest | None:
        path = self.root / LATEST_FILE
        return Latest.from_json(path.read_text()) if path.exists() else None

    def tag(self, name: str) -> str | None:
        path = self.root / TAGS_DIR / f"{name}.json"
        return Latest.from_json(path.read_text()).checkpoint_id if path.exists() else None

    def past_pool(self) -> list[str]:
        path = self.root / PAST_POOL_FILE
        if not path.exists():
            return []
        checkpoints: list[str] = json.loads(path.read_text())["checkpoints"]
        return checkpoints

    def resume_point(self) -> Latest | None:
        path = self.root / RESUME_FILE
        return Latest.from_json(path.read_text()) if path.exists() else None

    def restore(self, device: torch.device) -> Restored | None:
        point = self.resume_point()
        return None if point is None else load_checkpoint(self.path(point.checkpoint_id), device)

    def write(self, snapshot: Snapshot, gates: AllParity, sample: Padded) -> Written:
        checkpoint = CheckpointId(self.run_id, snapshot.progress.update)
        name = str(checkpoint)
        staging = self.root / f"{STAGING_PREFIX}{name}{STAGING_SUFFIX}"
        if staging.exists():
            shutil.rmtree(staging)
        staging.mkdir(parents=True)
        model = _raw_module(snapshot.model)
        if snapshot.full:
            torch.save(_state(snapshot, model), staging / STATE_FILE)
        export_onnx(model, staging / POLICY_FILE)
        write_parity_file(staging / PARITY_FILE, model, sample)
        write_atomic(staging / CURSOR_FILE, snapshot.cursor.to_json())

        target = self.path(name)
        if target.exists():
            target.rename(self.root / f"{name}{ORPHAN_SUFFIX}{_now()}")
        staging.rename(target)

        results = tuple(gates.check_all(target, model, sample))
        written = Written(name, snapshot.progress.update, snapshot.full, target, results)
        write_atomic(target / MANIFEST_FILE, _manifest(snapshot, written))
        if written.published:
            self._publish(snapshot, written)
            self._prune()
        return written

    def add_tags(self, written: Written, tags: tuple[str, ...]) -> None:
        """Tags a checkpoint this store already published."""
        if tags and written.published:
            self._write_tags(Latest(written.checkpoint_id, written.update), tags)

    def _write_tags(self, pointer: Latest, tags: tuple[str, ...]) -> None:
        for tag in tags:
            write_atomic(self.root / TAGS_DIR / f"{tag}.json", pointer.to_json())

    def _publish(self, snapshot: Snapshot, written: Written) -> None:
        pointer = Latest(written.checkpoint_id, snapshot.progress.update)
        self._write_tags(pointer, snapshot.tags)
        if snapshot.past_pool:
            pool = [*self.past_pool(), written.checkpoint_id]
            write_atomic(self.root / PAST_POOL_FILE, json.dumps({"checkpoints": pool}))
        if snapshot.full:
            write_atomic(self.root / RESUME_FILE, pointer.to_json())
        write_atomic(self.root / LATEST_FILE, pointer.to_json())

    def _kept(self) -> set[str]:
        pointers = [self.latest(), self.resume_point()]
        kept = {pointer.checkpoint_id for pointer in pointers if pointer is not None}
        tags = self.root / TAGS_DIR
        if tags.exists():
            kept |= {Latest.from_json(path.read_text()).checkpoint_id for path in tags.iterdir()}
        return kept | set(self.past_pool())

    def _prune(self) -> None:
        """Removes policy-only checkpoints beyond the newest `KEEP_POLICY_ONLY`."""
        kept = self._kept()
        policy_only = sorted(
            path
            for path in self.root.iterdir()
            if _is_checkpoint(path, self.run_id) and not (path / STATE_FILE).exists()
        )
        for path in policy_only[:-KEEP_POLICY_ONLY]:
            if path.name not in kept:
                shutil.rmtree(path)


def _state(snapshot: Snapshot, model: nn.Module) -> dict[str, Any]:
    return {
        StateKey.MODEL.value: model.state_dict(),
        StateKey.OPTIMIZER.value: snapshot.optimizer.state_dict(),
        StateKey.PROGRESS.value: snapshot.progress.to_dict(),
        StateKey.CONFIG.value: snapshot.config.to_json(),
        StateKey.TORCH_RNG.value: torch.get_rng_state(),
        StateKey.FEATURES.value: _policy_net(model).features.to_state(),
    }


def _manifest(snapshot: Snapshot, written: Written) -> str:
    progress = snapshot.progress
    manifest = {
        "checkpoint_id": written.checkpoint_id,
        "policy_version": progress.update,
        "run_id": snapshot.config.run_id,
        "stage": progress.stage.value,
        "parent_checkpoint": progress.parent,
        "created_at": _now(),
        "games": progress.games,
        "decisions": progress.decisions,
        "tags": list(snapshot.tags),
        "past_pool": snapshot.past_pool,
        "image_digest": os.environ.get(IMAGE_DIGEST_VAR),
        "engine_commit": snapshot.engine_commit,
        "schema_version": SCHEMA_VERSION,
        "encoder_version": ENCODER_VERSION,
        "schema_sha256": file_sha256(SCHEMA_PATH),
        "encoder_spec_sha256": local_spec_sha256(),
        "stamp": model_stamp(_policy_net(snapshot.model)).pairs(),
        "opset": spec().onnx_opset,
        "torch_version": torch.__version__,
        "full": snapshot.full,
        "files": {name: file_sha256(written.path / name) for name in snapshot.files},
        "parity": [result.to_dict() for result in written.parity],
        "parity_passed": written.published,
    }
    return json.dumps(manifest, indent=2, sort_keys=True)


def load_checkpoint(path: Path, device: torch.device) -> Restored:
    state = torch.load(path / STATE_FILE, map_location=device, weights_only=True)
    cursor = ShardCursor.from_json((path / CURSOR_FILE).read_text())
    return Restored(path.name, state, cursor)


def restore_rng(state: dict[str, Any]) -> None:
    torch.set_rng_state(state[StateKey.TORCH_RNG].cpu())


def saved_features(state: dict[str, Any]) -> TrainedFeatures:
    """The feature table the checkpoint's network trained with."""
    return TrainedFeatures.from_state(state[StateKey.FEATURES])


def model_state(state: dict[str, Any]) -> dict[str, Any]:
    weights: dict[str, Any] = state[StateKey.MODEL]
    return weights
