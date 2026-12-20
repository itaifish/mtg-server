"""The model on its device, its optimizer, and the bf16 autocast forward pass."""

from __future__ import annotations

import contextlib
from collections.abc import Iterator
from dataclasses import dataclass
from typing import Protocol

import torch
from mtg_contract.columnar import Padded
from torch import Tensor, nn

from mtg_learner.batch import PADDED_FIELDS, to_tensors
from mtg_learner.config import RunConfig
from mtg_learner.model import PolicyNet
from mtg_learner.trained_features import TrainedFeatures

CAND_MASK = PADDED_FIELDS.index("cand_mask")


@dataclass
class Forward:
    logits: Tensor
    value: Tensor
    cand_mask: Tensor


@dataclass
class Runtime:
    """`model` is what training calls, compiled or not. `raw` is the module it wraps."""

    raw: PolicyNet
    model: nn.Module
    optimizer: torch.optim.Optimizer
    device: torch.device
    bf16: bool
    grad_clip: float
    backward_tokens: int

    @contextlib.contextmanager
    def autocast(self) -> Iterator[None]:
        with torch.autocast(self.device.type, dtype=torch.bfloat16, enabled=self.bf16):
            yield

    def forward(self, padded: Padded) -> Forward:
        inputs = to_tensors(padded, self.device)
        with self.autocast():
            logits, value = self.model(*inputs)
        return Forward(logits.float(), value.float(), inputs[CAND_MASK])

    def step(self, loss: Tensor) -> float:
        self.optimizer.zero_grad(set_to_none=True)
        self.backward(loss, 1.0)
        return self.apply()

    def backward(self, loss: Tensor, weight: float) -> None:
        """Adds `weight` times the gradient of `loss` to the gradients that `apply` uses."""
        (loss * weight).backward()  # type: ignore[no-untyped-call]

    def apply(self) -> float:
        """Clips the summed gradients, steps the optimizer and clears them. Returns the norm."""
        norm = nn.utils.clip_grad_norm_(self.raw.parameters(), self.grad_clip)
        self.optimizer.step()
        self.optimizer.zero_grad(set_to_none=True)
        return float(norm)


class OptimizerSettings(Protocol):
    """The optimizer fields `BcConfig` and `PpoConfig` share."""

    @property
    def learning_rate(self) -> float: ...

    @property
    def adam_eps(self) -> float: ...

    @property
    def grad_clip(self) -> float: ...


def build_runtime(
    config: RunConfig,
    device: torch.device,
    settings: OptimizerSettings,
    features: TrainedFeatures | None = None,
) -> Runtime:
    """`features` is the table the network trains with, this build's by default."""
    torch.manual_seed(config.seed)
    raw = PolicyNet(config.model, features=features).to(device)
    optimizer = torch.optim.Adam(raw.parameters(), lr=settings.learning_rate, eps=settings.adam_eps)
    model: nn.Module = torch.compile(raw) if config.compile else raw  # type: ignore[assignment]
    return Runtime(
        raw, model, optimizer, device, config.bf16, settings.grad_clip, config.backward_tokens
    )
