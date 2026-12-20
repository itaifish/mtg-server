"""Behavior cloning on purposeful-bot episodes.

The policy head learns cross-entropy on the bot's choice. The value head learns the game's
outcome from every row, which is the return at `gamma = 1`, so PPO starts with a useful value.
"""

from __future__ import annotations

import time
from collections.abc import Sequence
from dataclasses import dataclass

import numpy as np
import torch
from torch import Tensor

from mtg_learner.batch import Episode, FlatIndex, gather, split_by_padded_tokens, token_counts
from mtg_learner.config import BcConfig
from mtg_learner.distributions import action_log_prob, masked_log_softmax
from mtg_learner.runtime import Forward, Runtime

VALUE_LOSS_SCALE = 0.5


@dataclass(frozen=True)
class BcLoss:
    total: Tensor
    cross_entropy: Tensor
    value: Tensor
    accuracy: Tensor


@dataclass(frozen=True)
class BcTargets:
    """The bot's choice and the game's outcome for each row."""

    action: Tensor
    outcome: Tensor


def bc_loss(out: Forward, targets: BcTargets, value_coef: float) -> BcLoss:
    log_probs = masked_log_softmax(out.logits, out.cand_mask)
    cross_entropy = -action_log_prob(log_probs, targets.action).mean()
    value_loss = VALUE_LOSS_SCALE * (out.value - targets.outcome).square().mean()
    with torch.no_grad():
        accuracy = (log_probs.argmax(dim=-1) == targets.action).float().mean()
    return BcLoss(cross_entropy + value_coef * value_loss, cross_entropy, value_loss, accuracy)


@dataclass(frozen=True)
class BcStats:
    decisions: int
    steps: int
    seconds: float
    cross_entropy: float
    value_loss: float
    accuracy: float

    @property
    def decisions_per_second(self) -> float:
        return self.decisions / self.seconds if self.seconds > 0 else 0.0


def bc_pass(
    runtime: Runtime, episodes: Sequence[Episode], config: BcConfig, rng: np.random.Generator
) -> BcStats:
    """Trains on every row of `episodes` once, in random minibatch order."""
    started = time.perf_counter()
    device = runtime.device
    index = FlatIndex.of(episodes)
    actions = torch.from_numpy(np.concatenate([ep.arrays.action for ep in episodes])).to(device)
    outcomes = torch.from_numpy(
        np.repeat(
            np.array([episode.outcome for episode in episodes], dtype=np.float32),
            [episode.length for episode in episodes],
        )
    ).to(device)
    chunks = max(1, -(-len(index) // config.minibatch))
    totals = np.zeros(3)
    tokens = token_counts(episodes)
    for chunk in np.array_split(rng.permutation(len(index)), chunks):
        for piece in split_by_padded_tokens(
            chunk.astype(np.int64), tokens, runtime.backward_tokens
        ):
            weight = len(piece) / len(chunk)
            batch = index.minibatch(piece)
            rows = torch.from_numpy(batch.flat).to(device)
            out = runtime.forward(gather(episodes, batch.selections))
            loss = bc_loss(out, BcTargets(actions[rows], outcomes[rows]), config.value_coef)
            runtime.backward(loss.total, weight)
            parts = (loss.cross_entropy, loss.value, loss.accuracy)
            totals += weight * np.array([float(part.detach()) for part in parts])
        runtime.apply()
    if device.type == "cuda":
        torch.cuda.synchronize(device)
    cross_entropy, value, accuracy = totals / chunks
    return BcStats(
        decisions=len(index),
        steps=chunks,
        seconds=time.perf_counter() - started,
        cross_entropy=float(cross_entropy),
        value_loss=float(value),
        accuracy=float(accuracy),
    )
