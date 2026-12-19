"""The decoupled PPO loss of the plan, section Algorithm, and per-deck advantage normalization.

`r_t = pi_theta / pi_prox` is clipped, and `rho_t` from V-trace weights each step, as in
decoupled PPO (Hilton et al., https://arxiv.org/abs/2110.00641).
"""

from __future__ import annotations

from dataclasses import dataclass

import torch
from torch import Tensor

from mtg_learner.config import PpoConfig
from mtg_learner.distributions import action_log_prob, entropy

VALUE_LOSS_SCALE = 0.5


@dataclass(frozen=True)
class LossParts:
    total: Tensor
    policy: Tensor
    value: Tensor
    entropy: Tensor
    clip_fraction: Tensor
    approx_kl: Tensor


@dataclass(frozen=True)
class StepTargets:
    """Per-row inputs of the loss, frozen for the update."""

    action: Tensor
    prox_logp: Tensor
    advantage: Tensor
    rho: Tensor
    value_target: Tensor


def ppo_loss(
    log_probs: Tensor,
    cand_mask: Tensor,
    value: Tensor,
    targets: StepTargets,
    config: PpoConfig,
) -> LossParts:
    new_logp = action_log_prob(log_probs, targets.action)
    log_ratio = new_logp - targets.prox_logp
    ratio = log_ratio.exp()
    clipped = ratio.clamp(1.0 - config.clip, 1.0 + config.clip)
    surrogate = torch.minimum(ratio * targets.advantage, clipped * targets.advantage)
    policy = -(targets.rho * surrogate).mean()
    value_loss = VALUE_LOSS_SCALE * (value - targets.value_target).square().mean()
    mean_entropy = entropy(log_probs, cand_mask).mean()
    total = policy + config.value_coef * value_loss - config.entropy_coef * mean_entropy
    with torch.no_grad():
        clip_fraction = ((ratio - 1.0).abs() > config.clip).float().mean()
        approx_kl = ((ratio - 1.0) - log_ratio).mean()
    return LossParts(total, policy, value_loss, mean_entropy, clip_fraction, approx_kl)


def normalize_per_deck(advantage: Tensor, deck: Tensor, eps: float) -> Tensor:
    """Zero mean and unit variance within each deck's rows."""
    out = torch.empty_like(advantage)
    for code in torch.unique(deck):
        rows = deck == code
        picked = advantage[rows]
        spread = picked.std(unbiased=False) if picked.numel() > 1 else picked.new_tensor(1.0)
        out[rows] = (picked - picked.mean()) / (spread + eps)
    return out
