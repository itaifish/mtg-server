"""Throttled actors and the learner, on a fake clock: neither side may wait on the other forever.

An actor pauses while the learner's published cursor leaves it `limit` unread rows, as
`bots/bot/src/throttle.rs` does. The learner publishes a cursor only after it consumes shards.
"""

import io
import json
from dataclasses import dataclass, field, replace
from pathlib import Path

import numpy as np
import torch
from conftest import GAMES_PER_SHARD, ROWS_PER_SHARD, TOY, small_config
from mtg_contract.episode import CheckpointId

from mtg_learner.checkpoint import CURSOR_FILE, CheckpointStore, Progress, Stage
from mtg_learner.config import RunConfig
from mtg_learner.cursor import ShardCursor
from mtg_learner.loop import (
    STARVED_SECONDS,
    WAIT_REPORT_SECONDS,
    Learner,
    LoopDeps,
    Setup,
    StopRules,
)
from mtg_learner.metrics import Count, EmfSink
from mtg_learner.parity import AllParity, OnnxRuntimeParity
from mtg_learner.shards import LocalShardStore, ShardKey
from mtg_learner.toy import ShardWriter, UniformPolicy, play

RUN = "stall"
CPU = torch.device("cpu")
ACTORS = ("actor-a", "actor-b")
# The steps.py sizing: the actors together may hold two update batches.
LIMIT = 2 * ROWS_PER_SHARD // len(ACTORS)
TICK = 1.0
DEADLINE = 3600.0
UPDATES = 2
WAITING = "WaitingForShardsSeconds"
QUIET_SECONDS = 5 * WAIT_REPORT_SECONDS


@dataclass
class ThrottledActor:
    writer: ShardWriter
    checkpoints: CheckpointStore
    rng: np.random.Generator
    wrote: dict[ShardKey, int] = field(default_factory=dict)

    def write(self, version: int) -> None:
        checkpoint = CheckpointId(RUN, version)
        episodes = play(TOY, UniformPolicy(), GAMES_PER_SHARD, self.rng, checkpoint).episodes
        path = self.writer.write(episodes)
        key = ShardKey.parse(path.relative_to(self.writer.root).as_posix())
        assert key is not None
        self.wrote[key] = ROWS_PER_SHARD

    def tick(self) -> None:
        latest = self.checkpoints.latest()
        if latest is None:
            return
        cursor_path = self.checkpoints.path(latest.checkpoint_id) / CURSOR_FILE
        cursor = ShardCursor.from_json(cursor_path.read_text())
        unread = sum(rows for key, rows in self.wrote.items() if not cursor.consumed(key))
        if unread + ROWS_PER_SHARD <= LIMIT:
            self.write(latest.policy_version)


@dataclass
class FleetClock:
    actors: list[ThrottledActor]
    time: float = 0.0

    def now(self) -> float:
        return self.time

    def sleep(self, seconds: float) -> None:
        self.time += max(seconds, TICK)
        for actor in self.actors:
            actor.tick()


def _learner(run_dir: Path, config: RunConfig, clock: FleetClock, out: io.StringIO) -> Learner:
    deps = LoopDeps(
        store=LocalShardStore(run_dir / "shards"),
        checkpoints=CheckpointStore(run_dir, RUN),
        gates=AllParity((OnnxRuntimeParity(),)),
        clock=clock,
        sink=EmfSink(RUN, out),
        should_stop=lambda: clock.now() >= DEADLINE,
    )
    return Learner(Setup(config, Stage.PPO, CPU, StopRules(max_updates=UPDATES)), deps)


def _fleet(run_dir: Path) -> list[ThrottledActor]:
    checkpoints = CheckpointStore(run_dir, RUN)
    return [
        ThrottledActor(
            ShardWriter(run_dir / "shards", RUN, actor_id, "selfplay"),
            checkpoints,
            np.random.default_rng(seed),
        )
        for seed, actor_id in enumerate(ACTORS)
    ]


def _records(out: io.StringIO) -> list[dict[str, float]]:
    return [json.loads(line) for line in out.getvalue().splitlines()]


def test_throttled_actors_holding_only_stale_rows_do_not_stall_the_learner(
    tmp_path: Path,
) -> None:
    config = small_config(RUN)
    actors = _fleet(tmp_path)
    clock = FleetClock(actors)
    out = io.StringIO()
    learner = _learner(tmp_path, config, clock, out)
    learner.start()
    behind = config.ppo.max_lag + 1
    learner.progress = Progress(Stage.PPO, behind, 0, 0, None)
    for actor in actors:
        actor.write(0)

    summary = learner.run()

    assert learner.counters.get(Count.STALE_EPISODES) > 0
    assert [record.update for record in summary.records] == [behind + 1, behind + UPDATES]
    assert clock.now() < DEADLINE
    assert clock.now() <= STARVED_SECONDS + UPDATES * len(ACTORS) * TICK + TICK


def test_a_learner_with_nothing_to_read_reports_its_wait_every_minute(tmp_path: Path) -> None:
    config = replace(small_config(RUN), seed=1)
    clock = FleetClock([])
    out = io.StringIO()
    deps = LoopDeps(
        store=LocalShardStore(tmp_path / "shards"),
        checkpoints=CheckpointStore(tmp_path, RUN),
        gates=AllParity((OnnxRuntimeParity(),)),
        clock=clock,
        sink=EmfSink(RUN, out),
        should_stop=lambda: clock.now() >= QUIET_SECONDS,
    )
    Learner(Setup(config, Stage.PPO, CPU), deps).run()
    waits = [record[WAITING] for record in _records(out) if WAITING in record]
    assert len(waits) == int(QUIET_SECONDS // WAIT_REPORT_SECONDS) - 1
    assert waits == sorted(waits)
