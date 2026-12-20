"""ONNX export of the inference graph, stamped for the inference service.

The graph takes `schema.json`'s ONNX inputs with `REF_SHIFT` already applied, as
`mtg_contract.columnar.collate_batch` builds them, and returns float32 `logits` and `value`.
"""

from __future__ import annotations

import copy
from pathlib import Path

import numpy as np
import onnx
import torch
from mtg_contract.columnar import Padded
from mtg_contract.spec import spec
from mtg_contract.stamp import Stamp
from torch import nn
from torch.export import Dim

from mtg_learner.batch import PADDED_FIELDS, to_tensors
from mtg_learner.model import PolicyNet

AXIS_NAMES = ("B", "T", "C")
# Sizes above 1 and unlike each other, so torch.export keeps every axis symbolic.
SAMPLE_SIZES = {"B": 3, "T": 5, "C": 7}
CPU = torch.device("cpu")


def sample_inputs() -> Padded:
    """A fixed all-legal batch whose sizes keep the batch, token and candidate axes dynamic."""
    constants = spec().constants
    size, tokens, cands = SAMPLE_SIZES["B"], SAMPLE_SIZES["T"], SAMPLE_SIZES["C"]
    return Padded(
        tokens_cat=np.zeros((size, tokens, constants.F_CAT), dtype=np.int64),
        tokens_num=np.zeros((size, tokens, constants.F_NUM), dtype=np.float32),
        token_mask=np.ones((size, tokens), dtype=np.bool_),
        cand_kind=np.ones((size, cands), dtype=np.int64),
        cand_card=np.zeros((size, cands), dtype=np.int64),
        cand_part=np.zeros((size, cands), dtype=np.int64),
        cand_ref=np.zeros((size, cands, constants.CAND_REFS), dtype=np.int64),
        cand_num=np.zeros((size, cands, constants.CAND_NUM), dtype=np.float32),
        cand_mask=np.ones((size, cands), dtype=np.bool_),
    )


def _dynamic_shapes() -> dict[str, dict[int, Dim]]:
    dims = {name: Dim(name) for name in AXIS_NAMES}
    shapes: dict[str, dict[int, Dim]] = {}
    for tensor in spec().onnx_inputs:
        shapes[tensor.name] = {
            axis: dims[size]
            for axis, size in enumerate(tensor.shape)
            if isinstance(size, str) and size in dims
        }
    return shapes


def inference_copy(model: nn.Module) -> PolicyNet:
    """A float32 CPU copy in evaluation mode, unwrapped from `torch.compile`."""
    raw = getattr(model, "_orig_mod", model)
    if not isinstance(raw, PolicyNet):
        raise TypeError(f"cannot export a {type(raw).__name__}")
    return copy.deepcopy(raw).to(CPU).float().eval()


class FeatureRowsError(ValueError):
    """The model's feature buffer is not the table its stamp names."""


def model_stamp(model: PolicyNet) -> Stamp:
    """The stamp of the feature table `model` trained with: this build's schema and encoder
    versions and card table, and the `features_version`, row count and SHA-256 of the saved
    table, which `TrainedFeatures` checked against its text."""
    tables = (
        (model.card_features, model.features.cards.model_input()),
        (model.card_parts, model.features.parts.model_input()),
    )
    if not all(
        torch.equal(buffer.detach().to(CPU, torch.float32), expected) for buffer, expected in tables
    ):
        raise FeatureRowsError(
            "the model's feature or part rows differ from the tables it was built with"
        )
    return model.features.stamp()


def stamp_props(model: onnx.ModelProto, stamp: Stamp) -> None:
    del model.metadata_props[:]
    for key, value in stamp.pairs().items():
        entry = model.metadata_props.add()
        entry.key = key
        entry.value = value


def export_onnx(model: nn.Module, path: Path, stamp: Stamp | None = None) -> None:
    """Writes `policy.onnx` with opset `schema.json` pins and the stamp as `metadata_props`.

    The stamp defaults to `model_stamp`, so `card_features_rows` and `card_parts_rows` are the row
    counts of the graph's feature and part constants. A given stamp must name those row counts.
    """
    contract = spec()
    names = [tensor.name for tensor in contract.onnx_inputs]
    if tuple(names) != PADDED_FIELDS:
        raise ValueError(f"schema.json ONNX inputs {names} differ from {list(PADDED_FIELDS)}")
    exported = inference_copy(model)
    stamped = stamp or model_stamp(exported)
    tables = (
        ("feature", stamped.card_features.rows, int(exported.card_features.shape[0])),
        ("part", stamped.card_parts.rows, int(exported.card_parts.shape[0])),
    )
    for table, named, held in tables:
        if named != held:
            raise FeatureRowsError(
                f"the stamp names {named} {table} rows and the model holds {held}"
            )
    inputs = to_tensors(sample_inputs(), CPU)
    with torch.no_grad():
        program = torch.onnx.export(
            exported,
            inputs,
            dynamo=True,
            opset_version=contract.onnx_opset,
            input_names=names,
            output_names=[tensor.name for tensor in contract.onnx_outputs],
            dynamic_shapes=_dynamic_shapes(),
            optimize=True,
            verbose=False,
        )
    if program is None:
        raise RuntimeError("torch.onnx.export returned no program")
    proto = program.model_proto
    stamp_props(proto, stamped)
    onnx.checker.check_model(proto)
    path.parent.mkdir(parents=True, exist_ok=True)
    onnx.save_model(proto, str(path))
