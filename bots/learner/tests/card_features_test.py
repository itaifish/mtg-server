"""The network keeps the feature table it trained with and reads newer cards as `<unknown>`."""

from __future__ import annotations

from pathlib import Path

import numpy as np
import onnxruntime as ort
import torch
from mtg_contract.columnar import Padded
from mtg_contract.features import feature_table
from mtg_contract.ids import UNKNOWN_CARD
from mtg_contract.spec import spec

from mtg_learner.batch import PADDED_FIELDS, to_tensors
from mtg_learner.config import ModelConfig
from mtg_learner.export import export_onnx, sample_inputs
from mtg_learner.layout import token_layout
from mtg_learner.model import CARD_FEATURES, PolicyNet
from mtg_learner.trained_features import TrainedFeatures

TINY = ModelConfig(d_model=16, layers=1, heads=2, feed_forward=32, head_hidden=16)
SEED = 3
CPU = torch.device("cpu")
ORT_PROVIDERS = ("CPUExecutionProvider",)
# A table that ends before the card the test names, as a checkpoint trained before
# that card joined would.
CHECKPOINT_ROWS = 10
NEW_CARD = 50
ATOL = 1e-6


def tiny(rows: int | None = None) -> PolicyNet:
    torch.manual_seed(SEED)
    return PolicyNet(TINY, features=TrainedFeatures.local(rows)).eval()


def with_card(padded: Padded, card: int) -> Padded:
    tokens_cat = padded.tokens_cat.copy()
    tokens_cat[:, :, token_layout().card_column] = card
    cand_card = np.full_like(padded.cand_card, card)
    fields = {name: getattr(padded, name) for name in PADDED_FIELDS}
    fields["tokens_cat"] = tokens_cat
    fields["cand_card"] = cand_card
    return Padded(**fields)


def test_the_checkpoint_saves_the_feature_table() -> None:
    state = tiny().state_dict()
    rows = len(feature_table().rows)
    assert tuple(state[CARD_FEATURES].shape) == (rows, spec().constants.F_CARD)
    older = tiny(CHECKPOINT_ROWS)
    assert older.card_features.shape[0] == CHECKPOINT_ROWS
    assert torch.equal(
        older.card_features, torch.from_numpy(feature_table().model_input()[:CHECKPOINT_ROWS])
    )


def test_a_card_past_the_table_reads_as_unknown() -> None:
    model = tiny(CHECKPOINT_ROWS)
    new = to_tensors(with_card(sample_inputs(), NEW_CARD), CPU)
    unknown = to_tensors(with_card(sample_inputs(), UNKNOWN_CARD), CPU)
    with torch.no_grad():
        assert torch.allclose(model(*new)[0], model(*unknown)[0], atol=ATOL)
        assert torch.allclose(model(*new)[1], model(*unknown)[1], atol=ATOL)


def test_the_onnx_graph_holds_the_table_and_clamps_new_cards(tmp_path: Path) -> None:
    path = tmp_path / "policy.onnx"
    export_onnx(tiny(CHECKPOINT_ROWS), path)
    session = ort.InferenceSession(str(path), providers=list(ORT_PROVIDERS))
    names = [entry.name for entry in session.get_inputs()]
    assert names == [tensor.name for tensor in spec().onnx_inputs]

    def run(card: int) -> list[np.ndarray]:
        padded = with_card(sample_inputs(), card)
        outputs: list[np.ndarray] = session.run(
            None, {name: getattr(padded, name) for name in names}
        )
        return outputs

    for new, unknown in zip(run(NEW_CARD), run(UNKNOWN_CARD), strict=True):
        np.testing.assert_allclose(new, unknown, atol=ATOL)
