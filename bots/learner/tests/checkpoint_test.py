import json
from dataclasses import dataclass, replace
from pathlib import Path

import numpy as np
import torch
from conftest import SMALL_MODEL, small_config
from mtg_contract.columnar import Padded
from torch import nn

from mtg_learner.archive import STATE_FILE
from mtg_learner.checkpoint import (
    LATEST_FILE,
    MANIFEST_FILE,
    RESUME_FILE,
    CheckpointStore,
    Progress,
    Snapshot,
    Stage,
)
from mtg_learner.cursor import ShardCursor
from mtg_learner.model import PolicyNet
from mtg_learner.parity import POLICY_FILE, AllParity, OnnxRuntimeParity, ParityResult, file_sha256
from mtg_learner.placeholder import placeholder_sample
from mtg_learner.retention import RETENTION
from mtg_learner.shards import ShardKey

RUN = "run"
UPDATE = 3
GAMES_PER_UPDATE = 10


@dataclass(frozen=True)
class FailingParity:
    def check(self, checkpoint_dir: Path, model: nn.Module, sample: Padded) -> ParityResult:
        del checkpoint_dir, model, sample
        return ParityResult("failing", False, 0, 1.0, 1.0, "forced failure")


def _snapshot(update: int, full: bool, **extra: object) -> Snapshot:
    model = PolicyNet(SMALL_MODEL)
    cursor = ShardCursor()
    cursor.mark(ShardKey("2026/12/19", "actor", update))
    snapshot = Snapshot(
        model=model,
        optimizer=torch.optim.Adam(model.parameters()),
        progress=Progress(Stage.PPO, update, update * GAMES_PER_UPDATE, update * 100, None),
        cursor=cursor,
        config=small_config(RUN),
        engine_commit="abc",
        tags=(),
        past_pool=False,
        full=full,
    )
    return replace(snapshot, **extra)  # type: ignore[arg-type]


def _sample() -> Padded:
    return placeholder_sample(np.random.default_rng(0), 4, 3)


GATES = AllParity((OnnxRuntimeParity(),))


def test_a_full_checkpoint_publishes_and_resumes(tmp_path: Path) -> None:
    store = CheckpointStore(tmp_path, RUN)
    written = store.write(
        _snapshot(UPDATE, True, tags=("milestone-1M",), past_pool=True), GATES, _sample()
    )
    assert written.published and written.checkpoint_id == "run-u00000003"
    manifest = json.loads((written.path / MANIFEST_FILE).read_text())
    assert manifest["files"][POLICY_FILE] == file_sha256(written.path / POLICY_FILE)
    assert manifest["parity_passed"] and manifest["policy_version"] == UPDATE
    assert store.latest() is not None and store.resume_point() is not None
    assert store.tag("milestone-1M") == written.checkpoint_id
    assert store.past_pool() == [written.checkpoint_id]
    restored = store.restore(torch.device("cpu"))
    assert restored is not None and restored.progress.games == UPDATE * GAMES_PER_UPDATE
    assert restored.cursor.consumed(ShardKey("2026/12/19", "actor", UPDATE))


def test_a_failed_parity_never_moves_latest(tmp_path: Path) -> None:
    store = CheckpointStore(tmp_path, RUN)
    store.write(_snapshot(1, True), GATES, _sample())
    failed = store.write(_snapshot(2, True), AllParity((FailingParity(),)), _sample())
    assert not failed.published
    latest = store.latest()
    assert latest is not None and latest.checkpoint_id == "run-u00000001"
    assert json.loads((failed.path / MANIFEST_FILE).read_text())["parity_passed"] is False


def test_policy_only_checkpoints_are_pruned_but_full_ones_stay(tmp_path: Path) -> None:
    store = CheckpointStore(tmp_path, RUN)
    store.write(_snapshot(0, True), GATES, _sample())
    for update in range(1, RETENTION.recent + 4):
        store.write(_snapshot(update, False), GATES, _sample())
    root = tmp_path / "checkpoints"
    policy_only = [path for path in root.glob("run-u*") if not (path / STATE_FILE).exists()]
    assert len(policy_only) == RETENTION.recent
    assert (root / "run-u00000000" / STATE_FILE).exists()
    resume = json.loads((root / RESUME_FILE).read_text())
    assert resume["checkpoint_id"] == "run-u00000000"
    assert json.loads((root / LATEST_FILE).read_text())["policy_version"] == RETENTION.recent + 3


def test_rewriting_an_unpublished_id_moves_the_old_directory_aside(tmp_path: Path) -> None:
    store = CheckpointStore(tmp_path, RUN)
    store.write(_snapshot(5, True), AllParity((FailingParity(),)), _sample())
    store.write(_snapshot(5, True), GATES, _sample())
    orphans = list((tmp_path / "checkpoints").glob("run-u00000005.orphan-*"))
    assert len(orphans) == 1
