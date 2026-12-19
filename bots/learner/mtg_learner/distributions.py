"""Masked log-probabilities over candidates, as `encoder.md`, Sampling, defines them."""

from __future__ import annotations

import torch
from mtg_contract.spec import spec
from torch import Tensor

MASKED_LOG_PROB = spec().constants.MASKED_LOG_PROB


def masked_log_softmax(logits: Tensor, mask: Tensor) -> Tensor:
    """Float32 log-softmax over the legal logits, with `MASKED_LOG_PROB` elsewhere.

    Subtracting the largest legal logit first keeps the sum finite, as the contract requires.
    """
    legal = logits.float().masked_fill(~mask, -torch.inf)
    peak = legal.amax(dim=-1, keepdim=True)
    shifted = legal - peak
    log_total = torch.logsumexp(shifted, dim=-1, keepdim=True)
    return (shifted - log_total).masked_fill(~mask, MASKED_LOG_PROB)


def action_log_prob(log_probs: Tensor, action: Tensor) -> Tensor:
    return log_probs.gather(1, action.unsqueeze(1)).squeeze(1)


def entropy(log_probs: Tensor, mask: Tensor) -> Tensor:
    probs = log_probs.exp()
    return -(probs * log_probs).masked_fill(~mask, 0.0).sum(dim=-1)
