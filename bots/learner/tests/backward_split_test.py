from dataclasses import replace
from pathlib import Path

import numpy as np
import torch
from conftest import small_config, write_cloning_shards, write_policy_shards

from mtg_learner.batch import Episode, split_by_padded_tokens, token_counts
from mtg_learner.bc import bc_pass
from mtg_learner.data import Mode, decode_shard
from mtg_learner.runtime import build_runtime
from mtg_learner.shards import ShardKey
from mtg_learner.update import ppo_update

# Toy rows hold one token each, so a budget of 16 splits each 48-row minibatch of the small
# config into three backward passes.
SMALL_BUDGET = 16
PASSES_PER_MINIBATCH = 3
MINIBATCH_ROWS = 48
EXAMPLE_BUDGET = 1000
LARGE_BUDGET = 1 << 30
SEED = 7
LEARNING_RATE = 0.1
NO_CLIP = 1e9


def _episodes(paths: list[Path], root: Path, mode: Mode) -> list[Episode]:
    episodes: list[Episode] = []
    for path in paths:
        key = ShardKey.parse(path.relative_to(root).as_posix())
        assert key is not None
        episodes.extend(decode_shard(key, path.read_bytes(), mode).episodes)
    return episodes


def _parameters_after(budget: int, train: str, episodes: list[Episode]) -> list[torch.Tensor]:
    config = replace(small_config("run"), backward_tokens=budget)
    settings = replace(config.ppo, learning_rate=LEARNING_RATE, grad_clip=NO_CLIP)
    runtime = build_runtime(config, torch.device("cpu"), settings)
    # Plain SGD moves each parameter in proportion to its summed gradient. Adam would divide
    # the scale out, so a wrong weight on each backward pass could still pass.
    runtime.optimizer = torch.optim.SGD(runtime.raw.parameters(), lr=LEARNING_RATE)
    rng = np.random.default_rng(SEED)
    if train == "bc":
        bc_pass(runtime, episodes, config.bc, rng)
    else:
        ppo_update(runtime, episodes, config.ppo, rng)
    return [parameter.detach().clone() for parameter in runtime.raw.parameters()]


def test_groups_cover_every_row_once_and_stay_within_the_budget() -> None:
    tokens = np.array([30] * 20 + [90] * 10 + [2000], dtype=np.int64)
    flat = np.random.default_rng(0).permutation(len(tokens)).astype(np.int64)
    groups = split_by_padded_tokens(flat, tokens, EXAMPLE_BUDGET)
    assert sorted(np.concatenate(groups).tolist()) == list(range(len(tokens)))
    assert [len(group) for group in groups] == [20, 10, 1]
    for group in groups[:-1]:
        assert len(group) * int(tokens[group].max()) <= EXAMPLE_BUDGET


def test_a_large_budget_keeps_the_minibatch_whole() -> None:
    tokens = np.full(50, 40, dtype=np.int64)
    flat = np.arange(50, dtype=np.int64)
    assert [len(group) for group in split_by_padded_tokens(flat, tokens, 50 * 40)] == [50]


def test_split_cloning_passes_train_the_same_parameters(tmp_path: Path) -> None:
    episodes = _episodes(write_cloning_shards(tmp_path, "run", 1), tmp_path, Mode.CLONING)
    assert (
        len(split_by_padded_tokens(np.arange(MINIBATCH_ROWS), token_counts(episodes), SMALL_BUDGET))
        == PASSES_PER_MINIBATCH
    )
    whole = _parameters_after(LARGE_BUDGET, "bc", episodes)
    split = _parameters_after(SMALL_BUDGET, "bc", episodes)
    for ours, theirs in zip(split, whole, strict=True):
        torch.testing.assert_close(ours, theirs, rtol=1e-4, atol=1e-5)


def test_split_ppo_updates_train_the_same_parameters(tmp_path: Path) -> None:
    episodes = _episodes(write_policy_shards(tmp_path, "run", 1), tmp_path, Mode.POLICY)
    whole = _parameters_after(LARGE_BUDGET, "ppo", episodes)
    split = _parameters_after(SMALL_BUDGET, "ppo", episodes)
    for ours, theirs in zip(split, whole, strict=True):
        torch.testing.assert_close(ours, theirs, rtol=1e-4, atol=1e-5)
