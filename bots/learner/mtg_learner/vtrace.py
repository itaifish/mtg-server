"""V-trace(lambda) value targets and advantages over whole episodes.

The recurrences are the plan's, section Algorithm:
`rho_t = min(rho_bar, ratio_t)`, `c_t = lambda * min(c_bar, ratio_t)`,
`delta_t = r_t + gamma * V_{t+1} - V_t`,
`v_t - V_t = rho_t * delta_t + gamma * c_t * (v_{t+1} - V_{t+1})` and
`A_t = delta_t + gamma * lambda * (v_{t+1} - V_{t+1})`, with `V` and `v - V` zero after the last
step. `ratio_t` is `pi_prox(a_t | x_t) / mu(a_t | x_t)`. The turn cap ends an episode like a
terminal, so nothing bootstraps past it.
"""

from __future__ import annotations

from dataclasses import dataclass

import torch
from torch import Tensor

from mtg_learner.config import PpoConfig


@dataclass(frozen=True)
class Recurrence:
    gamma: float
    lam: float
    rho_bar: float
    c_bar: float

    @classmethod
    def of(cls, config: PpoConfig) -> Recurrence:
        return cls(config.gamma, config.lam, config.rho_bar, config.c_bar)


@dataclass(frozen=True)
class Targets:
    """Flat over the episodes' rows, in episode order."""

    value_target: Tensor
    advantage: Tensor
    rho: Tensor


def _pad(flat: Tensor, lengths: Tensor) -> Tensor:
    longest = int(lengths.max())
    out = flat.new_zeros(len(lengths), longest)
    out[_valid(lengths, longest)] = flat
    return out


def _valid(lengths: Tensor, longest: int) -> Tensor:
    return torch.arange(longest, device=lengths.device)[None, :] < lengths[:, None]


def vtrace_padded(
    rewards: Tensor, values: Tensor, log_ratio: Tensor, valid: Tensor, recurrence: Recurrence
) -> tuple[Tensor, Tensor, Tensor]:
    """Targets, advantages and `rho` for [E, L] tensors whose real rows start at column 0."""
    ratio = log_ratio.exp()
    rho = ratio.clamp(max=recurrence.rho_bar)
    trace = recurrence.lam * ratio.clamp(max=recurrence.c_bar)
    values = values * valid
    episodes, longest = values.shape
    diff = values.new_zeros(episodes, longest)
    advantage = values.new_zeros(episodes, longest)
    next_value = values.new_zeros(episodes)
    next_diff = values.new_zeros(episodes)
    for step in range(longest - 1, -1, -1):
        delta = rewards[:, step] + recurrence.gamma * next_value - values[:, step]
        here = valid[:, step]
        diff[:, step] = torch.where(
            here, rho[:, step] * delta + recurrence.gamma * trace[:, step] * next_diff, 0.0
        )
        advantage[:, step] = torch.where(
            here, delta + recurrence.gamma * recurrence.lam * next_diff, 0.0
        )
        next_value = values[:, step]
        next_diff = diff[:, step]
    return values + diff, advantage, rho


def vtrace(
    rewards: Tensor,
    values: Tensor,
    log_ratio: Tensor,
    lengths: Tensor,
    recurrence: Recurrence,
) -> Targets:
    """Targets for flat rows of whole episodes with the given lengths."""
    longest = int(lengths.max())
    valid = _valid(lengths, longest)
    target, advantage, rho = vtrace_padded(
        _pad(rewards, lengths),
        _pad(values, lengths),
        _pad(log_ratio, lengths),
        valid,
        recurrence,
    )
    return Targets(target[valid], advantage[valid], rho[valid])
