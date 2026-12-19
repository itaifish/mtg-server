"""The exported graph against the PyTorch forward pass, with the contract's parity helpers."""

from pathlib import Path

import numpy as np
import onnx
import pytest
import torch
from mtg_contract.parity import Tolerance
from mtg_contract.spec import spec
from mtg_contract.stamp import Stamp

from mtg_learner.config import ModelConfig
from mtg_learner.export import AXIS_NAMES, export_onnx
from mtg_learner.model import PolicyNet
from mtg_learner.parity import (
    POLICY_FILE,
    OnnxRuntimeParity,
    compare_outputs,
    onnx_outputs,
    torch_outputs,
)
from mtg_learner.synthetic import Shape, random_padded

SHAPES = (Shape(1, 1, 2), Shape(16, 40, 9), Shape(33, 256, 31))
ONNX_DTYPES = {
    "int64": onnx.TensorProto.INT64,
    "float32": onnx.TensorProto.FLOAT,
    "bool": onnx.TensorProto.BOOL,
}


@pytest.fixture(scope="module")
def exported(tmp_path_factory: pytest.TempPathFactory) -> tuple[PolicyNet, Path]:
    torch.manual_seed(3)
    model = PolicyNet(ModelConfig())
    directory = tmp_path_factory.mktemp("export")
    export_onnx(model, directory / POLICY_FILE)
    return model, directory


@pytest.mark.parametrize("shape", SHAPES)
def test_onnxruntime_matches_pytorch_within_the_contract_tolerance(
    exported: tuple[PolicyNet, Path], shape: Shape
) -> None:
    model, directory = exported
    padded = random_padded(np.random.default_rng(shape.batch), shape)
    tolerance = Tolerance.from_spec()
    rows = compare_outputs(
        torch_outputs(model, padded),
        onnx_outputs(directory / POLICY_FILE, padded),
        padded.cand_mask,
        tolerance,
    )
    assert all(tolerance.passes(row) for row in rows)
    assert OnnxRuntimeParity().check(directory, model, padded).passed


def test_a_perturbed_weight_fails_parity(exported: tuple[PolicyNet, Path]) -> None:
    model, directory = exported
    perturbed = PolicyNet(ModelConfig())
    perturbed.load_state_dict(model.state_dict())
    with torch.no_grad():
        perturbed.policy_out.weight += 1e-2
        perturbed.value_out.weight += 1e-2
    padded = random_padded(np.random.default_rng(9), Shape(16, 20, 8))
    assert not OnnxRuntimeParity().check(directory, perturbed, padded).passed


def test_the_graph_has_the_contract_signature_and_stamp(exported: tuple[PolicyNet, Path]) -> None:
    _, directory = exported
    proto = onnx.load(str(directory / POLICY_FILE))
    contract = spec()
    assert [opset.version for opset in proto.opset_import if opset.domain == ""] == [
        contract.onnx_opset
    ]
    assert [entry.name for entry in proto.graph.input] == [t.name for t in contract.onnx_inputs]
    assert [entry.name for entry in proto.graph.output] == [t.name for t in contract.onnx_outputs]
    for entry, tensor in zip(proto.graph.input, contract.onnx_inputs, strict=True):
        assert entry.type.tensor_type.elem_type == ONNX_DTYPES[tensor.dtype]
        dims = [dim.dim_param or dim.dim_value for dim in entry.type.tensor_type.shape.dim]
        assert dims == [
            size if size in AXIS_NAMES else contract.size(size) for size in tensor.shape
        ]
    assert {entry.key: entry.value for entry in proto.metadata_props} == Stamp.local().pairs()
