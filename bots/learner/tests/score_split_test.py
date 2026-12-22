"""The no-gradient scoring pass before a PPO update holds at most `backward_tokens` padded
row-tokens in one forward pass, and the split changes no score."""

from dataclasses import replace
from pathlib import Path

import numpy as np
import torch
from conftest import small_config, write_policy_shards
from mtg_contract.columnar import Padded

from mtg_learner.batch import Episode, FlatIndex
from mtg_learner.data import Mode, decode_shard
from mtg_learner.runtime import Forward, Runtime, build_runtime
from mtg_learner.shards import ShardKey
from mtg_learner.update import score

# Toy rows hold one token each, so a budget of 16 splits each 48-row minibatch into three
# forward passes.
SMALL_BUDGET = 16
LARGE_BUDGET = 1 << 30
RUN_ID = "run"


def _episodes(root: Path) -> list[Episode]:
    episodes: list[Episode] = []
    for path in write_policy_shards(root, RUN_ID, 1):
        key = ShardKey.parse(path.relative_to(root).as_posix())
        assert key is not None
        episodes.extend(decode_shard(key, path.read_bytes(), Mode.POLICY).episodes)
    return episodes


class _Recording:
    """Wraps `Runtime.forward` and records the padded row-tokens of every call."""

    def __init__(self, runtime: Runtime) -> None:
        self.runtime = runtime
        self.row_tokens: list[int] = []

    def __call__(self, padded: Padded) -> Forward:
        rows, tokens = padded.token_mask.shape
        self.row_tokens.append(rows * tokens)
        return Runtime.forward(self.runtime, padded)


def _scored(budget: int, episodes: list[Episode]) -> tuple[torch.Tensor, torch.Tensor, list[int]]:
    config = replace(small_config(RUN_ID), backward_tokens=budget)
    runtime = build_runtime(config, torch.device("cpu"), config.ppo)
    recording = _Recording(runtime)
    runtime.forward = recording  # type: ignore[method-assign]
    logp, values = score(runtime, episodes, FlatIndex.of(episodes), config.ppo.minibatch)
    return logp, values, recording.row_tokens


def test_every_scoring_pass_stays_within_the_budget(tmp_path: Path) -> None:
    episodes = _episodes(tmp_path)
    _, _, whole = _scored(LARGE_BUDGET, episodes)
    _, _, split = _scored(SMALL_BUDGET, episodes)
    assert len(split) > len(whole)
    assert max(split) <= SMALL_BUDGET


def test_split_scoring_returns_the_same_scores(tmp_path: Path) -> None:
    episodes = _episodes(tmp_path)
    whole_logp, whole_values, _ = _scored(LARGE_BUDGET, episodes)
    split_logp, split_values, _ = _scored(SMALL_BUDGET, episodes)
    torch.testing.assert_close(split_logp, whole_logp, rtol=1e-4, atol=1e-5)
    torch.testing.assert_close(split_values, whole_values, rtol=1e-4, atol=1e-5)
    assert np.isfinite(split_logp.numpy()).all()
