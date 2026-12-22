"""One decoupled PPO update over a batch of whole episodes.

Before the update, the learner's current parameters (`pi_prox`) score every row once with no
gradient. Those log-probabilities and values feed V-trace, so stored actor values never become
targets. Then one pass in random minibatch order trains the policy and value heads.
"""

from __future__ import annotations

import time
from collections.abc import Sequence
from dataclasses import dataclass

import numpy as np
import torch
from numpy.typing import NDArray
from torch import Tensor

from mtg_learner.batch import Episode, FlatIndex, gather, split_by_padded_tokens, token_counts
from mtg_learner.config import PpoConfig
from mtg_learner.distributions import action_log_prob, masked_log_softmax
from mtg_learner.ppo import StepTargets, normalize, ppo_loss
from mtg_learner.runtime import Runtime
from mtg_learner.vtrace import Recurrence, vtrace

DECILES = 10


@dataclass(frozen=True)
class UpdateStats:
    decisions: int
    episodes: int
    seconds: float
    policy_loss: float
    value_loss: float
    entropy: float
    approx_kl: float
    clip_fraction: float
    mean_rho: float
    clip_fraction_by_decile: tuple[float, ...]
    mean_rho_by_decile: tuple[float, ...]

    @property
    def decisions_per_second(self) -> float:
        return self.decisions / self.seconds if self.seconds > 0 else 0.0


def _concat(episodes: Sequence[Episode], pick: str) -> NDArray[np.generic]:
    return np.concatenate([getattr(episode.arrays, pick) for episode in episodes])


def _behavior_logp(episodes: Sequence[Episode]) -> NDArray[np.float32]:
    rows = []
    for episode in episodes:
        logp = episode.arrays.behavior_logp
        if logp is None:
            raise ValueError("PPO needs behavior log-probabilities on every episode")
        rows.append(logp)
    return np.concatenate(rows).astype(np.float32)


def score(
    runtime: Runtime, episodes: Sequence[Episode], index: FlatIndex, minibatch: int
) -> tuple[Tensor, Tensor]:
    """`pi_prox(a_t | x_t)` as log-probabilities, and `V(x_t)`, for every row in flat order.

    Each forward pass holds at most `runtime.backward_tokens` padded row-tokens, as a training
    piece does. A minibatch of 4,096 rows padded to 512 tokens would otherwise need about
    30 GiB with no gradient."""
    actions = torch.from_numpy(_concat(episodes, "action")).to(runtime.device)
    logp = torch.empty(len(index), device=runtime.device)
    values = torch.empty(len(index), device=runtime.device)
    tokens = token_counts(episodes)
    runtime.model.eval()
    with torch.no_grad():
        for start in range(0, len(index), minibatch):
            chunk = np.arange(start, min(start + minibatch, len(index)), dtype=np.int64)
            for flat in split_by_padded_tokens(chunk, tokens, runtime.backward_tokens):
                batch = index.minibatch(flat)
                out = runtime.forward(gather(episodes, batch.selections))
                rows = torch.from_numpy(batch.flat).to(runtime.device)
                log_probs = masked_log_softmax(out.logits, out.cand_mask)
                logp[rows] = action_log_prob(log_probs, actions[rows])
                values[rows] = out.value
    runtime.model.train()
    return logp, values


def _length_deciles(episodes: Sequence[Episode]) -> NDArray[np.int64]:
    lengths = np.array([episode.length for episode in episodes])
    edges = np.quantile(lengths, np.linspace(0, 1, DECILES + 1)[1:-1])
    per_episode = np.searchsorted(edges, lengths, side="right")
    return np.repeat(per_episode, lengths).astype(np.int64)


def _by_decile(values: NDArray[np.float32], deciles: NDArray[np.int64]) -> tuple[float, ...]:
    return tuple(
        float(values[deciles == decile].mean()) if (deciles == decile).any() else float("nan")
        for decile in range(DECILES)
    )


def ppo_update(
    runtime: Runtime,
    episodes: Sequence[Episode],
    config: PpoConfig,
    rng: np.random.Generator,
) -> UpdateStats:
    started = time.perf_counter()
    device = runtime.device
    index = FlatIndex.of(episodes)
    prox_logp, values = score(runtime, episodes, index, config.minibatch)
    lengths = torch.tensor([episode.length for episode in episodes], device=device)
    rewards = torch.from_numpy(_concat(episodes, "reward")).to(device)
    behavior = torch.from_numpy(_behavior_logp(episodes)).to(device)
    targets = vtrace(rewards, values, prox_logp - behavior, lengths, Recurrence.of(config))
    advantage = normalize(targets.advantage, config.advantage_eps)
    actions = torch.from_numpy(_concat(episodes, "action")).to(device)

    clipped = np.zeros(len(index), dtype=np.float32)
    tokens = token_counts(episodes)
    totals = np.zeros(4)
    batches = 0
    for _ in range(config.epochs):
        for chunk in np.array_split(rng.permutation(len(index)), _chunks(len(index), config)):
            pieces = split_by_padded_tokens(chunk.astype(np.int64), tokens, runtime.backward_tokens)
            for piece in pieces:
                weight = len(piece) / len(chunk)
                batch = index.minibatch(piece)
                rows = torch.from_numpy(batch.flat).to(device)
                out = runtime.forward(gather(episodes, batch.selections))
                log_probs = masked_log_softmax(out.logits, out.cand_mask)
                step = StepTargets(
                    actions[rows],
                    prox_logp[rows],
                    advantage[rows],
                    targets.rho[rows],
                    targets.value_target[rows],
                )
                loss = ppo_loss(log_probs, out.cand_mask, out.value, step, config)
                runtime.backward(loss.total, weight)
                with torch.no_grad():
                    ratio = (action_log_prob(log_probs, step.action) - step.prox_logp).exp()
                    clipped[batch.flat] = ((ratio - 1.0).abs() > config.clip).float().cpu().numpy()
                parts = (loss.policy, loss.value, loss.entropy, loss.approx_kl)
                totals += weight * np.array([float(part.detach()) for part in parts])
            runtime.apply()
            batches += 1
    if device.type == "cuda":
        torch.cuda.synchronize(device)
    deciles = _length_deciles(episodes)
    rho = targets.rho.float().cpu().numpy()
    policy, value, entropy, kl = totals / max(batches, 1)
    return UpdateStats(
        decisions=len(index),
        episodes=len(episodes),
        seconds=time.perf_counter() - started,
        policy_loss=float(policy),
        value_loss=float(value),
        entropy=float(entropy),
        approx_kl=float(kl),
        clip_fraction=float(clipped.mean()),
        mean_rho=float(rho.mean()),
        clip_fraction_by_decile=_by_decile(clipped, deciles),
        mean_rho_by_decile=_by_decile(rho, deciles),
    )


def _chunks(rows: int, config: PpoConfig) -> int:
    return max(1, -(-rows // config.minibatch))
