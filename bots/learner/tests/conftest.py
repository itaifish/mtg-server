"""Shared builders for the learner tests: a small model and toy shards."""

from dataclasses import replace
from pathlib import Path

import numpy as np
from mtg_contract.episode import CheckpointId

from mtg_learner.config import BcConfig, CheckpointConfig, ModelConfig, PpoConfig, RunConfig
from mtg_learner.toy import OraclePolicy, ShardWriter, ToyTask, UniformPolicy, play

SMALL_MODEL = ModelConfig(d_model=32, layers=1, heads=2, feed_forward=64, head_hidden=32)
TOY = ToyTask()
GAMES_PER_SHARD = 32
ROWS_PER_SHARD = GAMES_PER_SHARD * TOY.steps


def small_config(
    run_id: str, interval_seconds: float = CheckpointConfig.interval_seconds
) -> RunConfig:
    return RunConfig(
        run_id=run_id,
        model=SMALL_MODEL,
        ppo=replace(PpoConfig(), update_batch=ROWS_PER_SHARD, minibatch=64),
        bc=replace(BcConfig(), pass_batch=ROWS_PER_SHARD, minibatch=64),
        checkpoint=replace(
            CheckpointConfig(), poll_seconds=0.0, parity_rows=16, interval_seconds=interval_seconds
        ),
        bf16=False,
    )


def write_policy_shards(
    root: Path, run_id: str, count: int, version: int = 0, seed: int = 0
) -> list[Path]:
    writer = ShardWriter(root, run_id, "actor-a", "selfplay")
    rng = np.random.default_rng(seed)
    checkpoint = CheckpointId(run_id, version)
    return [
        writer.write(play(TOY, UniformPolicy(), GAMES_PER_SHARD, rng, checkpoint).episodes)
        for _ in range(count)
    ]


def write_cloning_shards(root: Path, run_id: str, count: int, seed: int = 0) -> list[Path]:
    writer = ShardWriter(root, run_id, "bc-actor", "bc")
    rng = np.random.default_rng(seed)
    return [
        writer.write(play(TOY, OraclePolicy(), GAMES_PER_SHARD, rng, None).episodes)
        for _ in range(count)
    ]
