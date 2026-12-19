from dataclasses import fields

import numpy as np
import torch
from mtg_contract.columnar import Padded

from mtg_learner.batch import FIELD_AXES, Axis, to_tensors
from mtg_learner.config import ModelConfig
from mtg_learner.model import PolicyNet, parameter_count, transformer_parameter_count
from mtg_learner.synthetic import Shape, random_padded

CPU = torch.device("cpu")
EXTRA = 5
TRANSFORMER_PARAMETERS = (3_100_000, 3_250_000)


def _pad_more(padded: Padded) -> Padded:
    out = {}
    for entry in fields(Padded):
        value = getattr(padded, entry.name)
        axis = FIELD_AXES[entry.name]
        if axis is Axis.ROW:
            out[entry.name] = value
            continue
        widths = [(0, 0)] * value.ndim
        widths[1] = (0, EXTRA)
        out[entry.name] = np.pad(value, widths)
    return Padded(**out)


def test_the_full_network_has_the_spec_transformer_size() -> None:
    model = PolicyNet(ModelConfig())
    low, high = TRANSFORMER_PARAMETERS
    assert low <= transformer_parameter_count(model) <= high
    assert parameter_count(model) > transformer_parameter_count(model)


def test_outputs_have_the_onnx_shapes_and_dtypes() -> None:
    model = PolicyNet(ModelConfig()).eval()
    padded = random_padded(np.random.default_rng(0), Shape(4, 9, 6))
    with torch.no_grad():
        logits, value = model(*to_tensors(padded, CPU))
    assert logits.shape == (4, 6) and logits.dtype == torch.float32
    assert value.shape == (4,) and value.dtype == torch.float32
    assert bool((value.abs() <= 1.0).all())


def test_padding_does_not_change_real_outputs() -> None:
    torch.manual_seed(0)
    model = PolicyNet(ModelConfig(d_model=64, layers=2, heads=4, feed_forward=128)).eval()
    padded = random_padded(np.random.default_rng(1), Shape(6, 12, 7))
    with torch.no_grad():
        logits, value = model(*to_tensors(padded, CPU))
        wide_logits, wide_value = model(*to_tensors(_pad_more(padded), CPU))
    mask = torch.from_numpy(padded.cand_mask)
    torch.testing.assert_close(
        wide_logits[:, : mask.shape[1]][mask], logits[mask], atol=1e-5, rtol=1e-5
    )
    torch.testing.assert_close(wide_value, value, atol=1e-5, rtol=1e-5)


def test_bf16_autocast_runs_and_returns_float32() -> None:
    model = PolicyNet(ModelConfig(d_model=64, layers=1, heads=4, feed_forward=128))
    padded = random_padded(np.random.default_rng(2), Shape(3, 5, 4))
    with torch.autocast("cpu", dtype=torch.bfloat16):
        logits, value = model(*to_tensors(padded, CPU))
    assert logits.dtype == torch.float32 and value.dtype == torch.float32
    assert bool(torch.isfinite(logits).all()) and bool(torch.isfinite(value).all())
