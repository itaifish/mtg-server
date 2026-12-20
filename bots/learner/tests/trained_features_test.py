"""A checkpoint keeps the feature table it trained with, so a run resumes and exports under a
table from another `features_version` with another column count."""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np
import onnx
import pytest
import torch
from conftest import SMALL_MODEL, small_config, write_policy_shards
from mtg_contract.names import StampKey
from mtg_contract.version import FEATURES_VERSION

from mtg_learner.checkpoint import MANIFEST_FILE, CheckpointStore, Progress, Snapshot, Stage
from mtg_learner.cursor import ShardCursor
from mtg_learner.loop import Learner, LoopDeps, Setup, StopRules
from mtg_learner.model import PolicyNet
from mtg_learner.parity import POLICY_FILE, AllParity, OnnxRuntimeParity
from mtg_learner.placeholder import placeholder_sample
from mtg_learner.shards import LocalShardStore
from mtg_learner.trained_features import SavedTable, TrainedFeatures, TrainedFeaturesError

RUN = "run"
SOURCE_RUN = "source"
SAMPLE_ROWS = 4
SAMPLE_CANDS = 3
CPU = torch.device("cpu")
OLDER_VERSION = FEATURES_VERSION - 1
OLDER_ROWS = 10
OLDER_COLUMNS = 3
OLDER_PARTS = 4
GATES = AllParity((OnnxRuntimeParity(),))


def _table(leading: list[str], rows: int) -> SavedTable:
    header = ",".join([*leading, *(f"old_{column}" for column in range(OLDER_COLUMNS))])
    lines = [header] + [
        ",".join(
            [str(row), *([f"key{row}"] if len(leading) > 1 else [])]
            + [str(row * column) for column in range(OLDER_COLUMNS)]
        )
        for row in range(rows)
    ]
    return SavedTable.prefix("\n".join(lines) + "\n", rows, len(leading))


def older_features() -> TrainedFeatures:
    return TrainedFeatures(
        OLDER_VERSION, _table(["id"], OLDER_ROWS), _table(["id", "key"], OLDER_PARTS)
    )


def test_the_saved_table_round_trips_and_checks_its_hash() -> None:
    features = older_features()
    assert TrainedFeatures.from_state(features.to_state()) == features
    state = features.to_state()
    cards = state["cards"] | {"csv": features.cards.text.replace("9,0,9,18", "9,0,9,19")}
    with pytest.raises(TrainedFeaturesError):
        TrainedFeatures.from_state(state | {"cards": cards})


def test_the_local_prefix_names_the_build_table_prefix() -> None:
    local = TrainedFeatures.local(OLDER_ROWS)
    assert local.cards.raw().shape[0] == OLDER_ROWS
    assert TrainedFeatures.from_state(local.to_state()) == local


def _older_checkpoint(root: Path) -> Path:
    """A full BC checkpoint whose network trained with `older_features`."""
    model = PolicyNet(SMALL_MODEL, features=older_features())
    snapshot = Snapshot(
        model=model,
        optimizer=torch.optim.Adam(model.parameters()),
        progress=Progress(Stage.CLONING, 0, 0, 0, None),
        cursor=ShardCursor(),
        config=small_config(SOURCE_RUN),
        engine_commit=None,
        tags=(),
        past_pool=False,
        full=True,
    )
    written = CheckpointStore(root, SOURCE_RUN).write(
        snapshot, GATES, placeholder_sample(np.random.default_rng(0), SAMPLE_ROWS, SAMPLE_CANDS)
    )
    assert written.published
    return written.path


def _learner(run_dir: Path, rules: StopRules, init_from: Path | None) -> Learner:
    setup = Setup(small_config(RUN, 0.0), Stage.PPO, CPU, rules, init_from)
    return Learner(
        setup,
        LoopDeps(LocalShardStore(run_dir / "shards"), CheckpointStore(run_dir, RUN), GATES),
    )


def test_a_run_starts_resumes_and_exports_an_older_features_checkpoint(tmp_path: Path) -> None:
    source = _older_checkpoint(tmp_path / "source")
    run_dir = tmp_path / "run"
    _learner(run_dir, StopRules(idle_seconds=0.0), source).start()

    write_policy_shards(run_dir / "shards", RUN, 1)
    resumed = _learner(run_dir, StopRules(idle_seconds=0.0, max_updates=1), None)
    summary = resumed.run()
    assert summary.resumed_from is not None
    assert resumed.runtime.raw.card_projection.in_features == OLDER_COLUMNS
    newest = summary.checkpoints[-1]
    proto = onnx.load(str(newest.path / POLICY_FILE))
    stamped = {entry.key: entry.value for entry in proto.metadata_props}
    assert stamped[StampKey.FEATURES_VERSION] == str(OLDER_VERSION)
    assert stamped[StampKey.CARD_FEATURES_ROWS] == str(OLDER_ROWS)
    assert stamped[StampKey.CARD_FEATURES_SHA256] == older_features().cards.table.sha256
    assert resumed.runtime.raw.part_projection.in_features == OLDER_COLUMNS
    manifest = json.loads((newest.path / MANIFEST_FILE).read_text())
    assert manifest["stamp"] == stamped
