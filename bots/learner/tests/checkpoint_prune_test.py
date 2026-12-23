"""`CheckpointStore` prunes to the working set, and only what its archive holds."""

from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
import torch
from conftest import SMALL_MODEL, small_config

from mtg_learner.archive import STATE_FILE
from mtg_learner.checkpoint import CheckpointStore, Progress, Snapshot, Stage
from mtg_learner.cursor import ShardCursor
from mtg_learner.model import PolicyNet
from mtg_learner.parity import AllParity, OnnxRuntimeParity
from mtg_learner.placeholder import placeholder_sample
from mtg_learner.retention import Retention

RUN = "run"
RETENTION = Retention(states=1, recent=2, past_pool=1)
GATES = AllParity((OnnxRuntimeParity(),))
UPDATES = 6
FULL_EVERY = 2
PAST_POOL_EVERY = 4


@dataclass
class FakeArchive:
    held: set[str] = field(default_factory=set)
    asked: list[str] = field(default_factory=list)

    def holds(self, checkpoint_id: str, files: Mapping[str, int]) -> bool:
        self.asked.append(checkpoint_id)
        return checkpoint_id in self.held and bool(files)


def _id(update: int) -> str:
    return f"{RUN}-u{update:08d}"


def _write(store: CheckpointStore, update: int) -> None:
    model = PolicyNet(SMALL_MODEL)
    snapshot = Snapshot(
        model=model,
        optimizer=torch.optim.Adam(model.parameters()),
        progress=Progress(Stage.PPO, update, update, update, None),
        cursor=ShardCursor(),
        config=small_config(RUN),
        engine_commit=None,
        tags=(),
        past_pool=update > 0 and update % PAST_POOL_EVERY == 0,
        full=update % FULL_EVERY == 0,
    )
    store.write(snapshot, GATES, placeholder_sample(np.random.default_rng(0), 4, 3))


def _on_disk(root: Path) -> dict[str, bool]:
    return {
        path.name: (path / STATE_FILE).exists() for path in (root / "checkpoints").glob(f"{RUN}-u*")
    }


def _store(tmp_path: Path, archive: FakeArchive) -> CheckpointStore:
    store = CheckpointStore(tmp_path, RUN, archive, RETENTION)
    for update in range(UPDATES):
        _write(store, update)
        archive.held.add(_id(update))
    return store


def test_a_checkpoint_the_archive_does_not_hold_is_never_pruned(tmp_path: Path) -> None:
    archive = FakeArchive()
    store = CheckpointStore(tmp_path, RUN, archive, RETENTION)
    for update in range(UPDATES):
        _write(store, update)
    assert archive.asked
    assert _on_disk(tmp_path) == {
        _id(update): update % FULL_EVERY == 0 for update in range(UPDATES)
    }


def test_held_checkpoints_are_pruned_to_the_working_set(tmp_path: Path) -> None:
    _store(tmp_path, FakeArchive())
    assert _on_disk(tmp_path) == {
        _id(4): True,
        _id(5): False,
    }


def test_the_resume_point_stays_whole_after_pruning(tmp_path: Path) -> None:
    store = _store(tmp_path, FakeArchive())
    restored = store.restore(torch.device("cpu"))
    assert restored is not None and restored.checkpoint_id == _id(4)
