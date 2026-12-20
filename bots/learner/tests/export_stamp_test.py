"""The exported stamp names the feature rows the graph holds, not the build's table."""

from __future__ import annotations

import dataclasses
from pathlib import Path

import onnx
import pytest
import torch
from mtg_contract.features import feature_table
from mtg_contract.ids import TableStamp
from mtg_contract.names import StampKey
from mtg_contract.stamp import Stamp
from mtg_contract.version import FEATURES_VERSION

from mtg_learner.config import ModelConfig
from mtg_learner.export import FeatureRowsError, export_onnx, model_stamp
from mtg_learner.model import PolicyNet
from mtg_learner.trained_features import TrainedFeatures

TINY = ModelConfig(d_model=16, layers=1, heads=2, feed_forward=32, head_hidden=16)
SEED = 5
# A table that ends before the build's, as a checkpoint trained before later cards joined.
CHECKPOINT_ROWS = 10


def tiny(rows: int) -> PolicyNet:
    torch.manual_seed(SEED)
    return PolicyNet(TINY, features=TrainedFeatures.local(rows)).eval()


def props(path: Path) -> dict[str, str]:
    model = onnx.load(str(path))
    return {entry.key: entry.value for entry in model.metadata_props}


def test_the_onnx_stamp_names_the_models_feature_rows(tmp_path: Path) -> None:
    path = tmp_path / "policy.onnx"
    export_onnx(tiny(CHECKPOINT_ROWS), path)
    stamped = props(path)
    prefix = feature_table().prefix_stamp(CHECKPOINT_ROWS)
    assert stamped[StampKey.CARD_FEATURES_ROWS] == str(CHECKPOINT_ROWS)
    assert stamped[StampKey.CARD_FEATURES_SHA256] == prefix.sha256
    assert stamped[StampKey.FEATURES_VERSION] == str(FEATURES_VERSION)
    assert Stamp.read(stamped.get) == model_stamp(tiny(CHECKPOINT_ROWS))


def test_rows_the_table_does_not_hold_need_their_stamp() -> None:
    model = tiny(CHECKPOINT_ROWS)
    with torch.no_grad():
        model.card_features[1] += 1.0
    with pytest.raises(FeatureRowsError):
        model_stamp(model)


def test_a_stamp_for_another_row_count_is_refused(tmp_path: Path) -> None:
    wrong = dataclasses.replace(
        Stamp.local(), card_features=TableStamp(CHECKPOINT_ROWS + 1, "0" * 64)
    )
    with pytest.raises(FeatureRowsError):
        export_onnx(tiny(CHECKPOINT_ROWS), tmp_path / "policy.onnx", wrong)
