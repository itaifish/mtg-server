"""Stage loops: resume after a kill mid-update, the lag limit, and cloning to bc-final."""

from collections.abc import Callable, Sequence
from pathlib import Path

import numpy as np
import pytest
import torch
from conftest import small_config, write_cloning_shards, write_policy_shards

import mtg_learner.loop as loop_module
from mtg_learner.batch import Episode
from mtg_learner.checkpoint import CheckpointStore, Stage
from mtg_learner.config import PpoConfig, RunConfig
from mtg_learner.loop import Learner, LoopDeps, Setup, StopRules, Summary
from mtg_learner.metrics import Count
from mtg_learner.parity import AllParity, OnnxRuntimeParity
from mtg_learner.runtime import Runtime
from mtg_learner.shards import LocalShardStore, ShardKey
from mtg_learner.update import UpdateStats, ppo_update

RUN = "run"
CPU = torch.device("cpu")
SHARDS = 6
KILL_AT = 4
LONG_INTERVAL = 1e9
CLONING_SHARDS = 3


class KilledError(RuntimeError):
    pass


def _deps(run_dir: Path, config: RunConfig) -> LoopDeps:
    return LoopDeps(
        store=LocalShardStore(run_dir / "shards"),
        checkpoints=CheckpointStore(run_dir, config.run_id),
        gates=AllParity((OnnxRuntimeParity(),)),
    )


def _learner(run_dir: Path, config: RunConfig, stage: Stage = Stage.PPO) -> Learner:
    return Learner(Setup(config, stage, CPU, StopRules(idle_seconds=0.0)), _deps(run_dir, config))


def _killing(after: int) -> Callable[..., UpdateStats]:
    calls = {"count": 0}

    def update(
        runtime: Runtime, episodes: Sequence[Episode], config: PpoConfig, rng: np.random.Generator
    ) -> UpdateStats:
        calls["count"] += 1
        if calls["count"] == after:
            raise KilledError
        return ppo_update(runtime, episodes, config, rng)

    return update


def _key(root: Path, path: Path) -> ShardKey:
    key = ShardKey.parse(path.relative_to(root).as_posix())
    assert key is not None
    return key


def _lineage(
    first: list[loop_module.UpdateRecord], resumed_at: int, second: Summary
) -> list[ShardKey]:
    kept = [record for record in first if record.update <= resumed_at]
    return [key for record in [*kept, *second.records] for key in record.shards]


@pytest.mark.parametrize("interval", [0.0, LONG_INTERVAL])
def test_a_kill_mid_update_loses_and_repeats_no_shard(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, interval: float
) -> None:
    config = small_config(RUN, interval)
    paths = write_policy_shards(tmp_path / "shards", RUN, SHARDS)
    every = {_key(tmp_path / "shards", path) for path in paths}

    first = _learner(tmp_path, config)
    monkeypatch.setattr(loop_module, "ppo_update", _killing(KILL_AT))
    with pytest.raises(KilledError):
        first.run()
    monkeypatch.setattr(loop_module, "ppo_update", ppo_update)

    second = _learner(tmp_path, config).run()
    assert second.resumed_from is not None
    resumed_at = int(second.resumed_from.rsplit("-u", 1)[1])
    expected_resume = KILL_AT - 1 if interval == 0.0 else 0
    assert resumed_at == expected_resume
    lineage = _lineage(first.summary.records, resumed_at, second)
    assert sorted(lineage) == sorted(every)
    assert second.final is not None and second.final.update == SHARDS


def test_episodes_past_the_lag_limit_are_dropped_and_counted(tmp_path: Path) -> None:
    config = small_config(RUN)
    write_policy_shards(tmp_path / "shards", RUN, 1, version=0)
    learner = _learner(tmp_path, config)
    learner.start()
    learner.progress = learner.progress.__class__(Stage.PPO, config.ppo.max_lag + 1, 0, 0, None)
    summary = learner.run()
    assert summary.records == []
    assert learner.counters.get(Count.STALE_EPISODES) > 0
    assert learner.counters.get(Count.EPISODES) == 0


def test_cloning_trains_every_shard_once_and_tags_bc_final(tmp_path: Path) -> None:
    config = small_config("bc")
    write_cloning_shards(tmp_path / "shards", "bc", CLONING_SHARDS)
    learner = _learner(tmp_path, config, Stage.CLONING)
    summary = learner.run()
    assert sum(len(record.shards) for record in summary.records) == CLONING_SHARDS
    store = CheckpointStore(tmp_path, "bc")
    tagged = store.tag("bc-final")
    latest = store.latest()
    assert tagged is not None and latest is not None and tagged == latest.checkpoint_id
    assert store.resume_point() is not None
