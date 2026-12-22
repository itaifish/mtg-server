"""The training loop for both stages: collect whole shards, train, publish and checkpoint.

An update trains on whole shards only, and the cursor marks them after the update. A full
checkpoint therefore pairs the weights with exactly the shards they have seen, and a restart
from it neither loses nor repeats a shard.
"""

from __future__ import annotations

import logging
import time
from collections.abc import Callable
from dataclasses import dataclass, field, replace
from pathlib import Path
from typing import Protocol

import numpy as np
import torch
from mtg_contract.columnar import Padded

from mtg_learner.batch import Episode, FlatIndex, gather
from mtg_learner.bc import BcStats, bc_pass
from mtg_learner.checkpoint import (
    CheckpointStore,
    Progress,
    Snapshot,
    Stage,
    StateKey,
    Written,
    load_checkpoint,
    model_state,
    restore_rng,
    saved_features,
)
from mtg_learner.config import RunConfig
from mtg_learner.cursor import ShardCursor
from mtg_learner.data import LoadedShard, Mode, ShardFeed
from mtg_learner.metrics import Count, Counters, EmfSink
from mtg_learner.parity import AllParity
from mtg_learner.placeholder import placeholder_sample
from mtg_learner.runtime import Runtime, build_runtime
from mtg_learner.shards import ShardKey, ShardStore
from mtg_learner.trained_features import TrainedFeatures
from mtg_learner.update import UpdateStats, ppo_update

STAGE_MODES = {Stage.CLONING: Mode.CLONING, Stage.PPO: Mode.POLICY}
BC_FINAL = "bc-final"
FINAL_TAGS: dict[Stage, tuple[str, ...]] = {Stage.CLONING: (BC_FINAL,), Stage.PPO: ()}
PLACEHOLDER_ROWS = 8
PLACEHOLDER_CANDS = 6
# Each actor closes a shard every 30 seconds while it plays, so a minute with no new shard means
# every actor has stopped. A throttled actor starts games again only when the published cursor
# shows its shards consumed, and the learner only publishes after it consumes. Once that minute
# passes, the learner trains on the shards it holds, or consumes them when the lag limit dropped
# every episode in them.
STARVED_SECONDS = 60.0
WAIT_REPORT_SECONDS = 60.0

LOG = logging.getLogger(__name__)


class Clock(Protocol):
    def now(self) -> float: ...

    def sleep(self, seconds: float) -> None: ...


class WallClock:
    def now(self) -> float:
        return time.monotonic()

    def sleep(self, seconds: float) -> None:
        time.sleep(seconds)


@dataclass(frozen=True)
class StopRules:
    """When this process stops. A stop always writes a full checkpoint first.

    `idle_seconds` stops after that long with no new shard, `target_games` once the run has
    accepted that many games, and `max_updates` after that many updates in this process.
    """

    idle_seconds: float | None = None
    target_games: int | None = None
    max_updates: int | None = None


@dataclass(frozen=True)
class UpdateRecord:
    update: int
    shards: tuple[ShardKey, ...]
    decisions: int
    games: int
    decisions_per_second: float


@dataclass
class Summary:
    records: list[UpdateRecord] = field(default_factory=list)
    checkpoints: list[Written] = field(default_factory=list)
    final: Progress | None = None
    resumed_from: str | None = None


@dataclass(frozen=True)
class Collected:
    shards: tuple[LoadedShard, ...]
    episodes: tuple[Episode, ...]

    @property
    def decisions(self) -> int:
        return sum(episode.length for episode in self.episodes)

    @property
    def games(self) -> int:
        return len({episode.episode_id for episode in self.episodes})

    @property
    def engine_commit(self) -> str | None:
        return self.shards[-1].metadata.engine_commit if self.shards else None


@dataclass
class LoopDeps:
    store: ShardStore
    checkpoints: CheckpointStore
    gates: AllParity
    clock: Clock = field(default_factory=WallClock)
    sink: EmfSink | None = None
    should_stop: Callable[[], bool] = lambda: False


@dataclass(frozen=True)
class Setup:
    """What to train. `init_from` is a checkpoint directory whose weights start a new run."""

    config: RunConfig
    stage: Stage
    device: torch.device
    rules: StopRules = field(default_factory=StopRules)
    init_from: Path | None = None


class Learner:
    def __init__(self, setup: Setup, deps: LoopDeps) -> None:
        config = setup.config
        self.config = config
        self.stage = setup.stage
        self.deps = deps
        self.device = setup.device
        self.rules = setup.rules
        self.init_from = setup.init_from
        stage = setup.stage
        self.counters = Counters()
        self.feed = ShardFeed(deps.store, STAGE_MODES[stage], self.counters)
        self.rng = np.random.default_rng(config.seed)
        self.runtime = self._build()
        self.cursor = ShardCursor()
        self.progress = Progress(stage, 0, 0, 0, None)
        self.sample: Padded = placeholder_sample(
            np.random.default_rng(config.seed), PLACEHOLDER_ROWS, PLACEHOLDER_CANDS
        )
        self.engine_commit: str | None = None
        self.summary = Summary()
        self._started = False

    def _build(self, features: TrainedFeatures | None = None) -> Runtime:
        settings = self.config.bc if self.stage is Stage.CLONING else self.config.ppo
        return build_runtime(self.config, self.device, settings, features)

    def start(self) -> None:
        """Resumes, or begins a run. A new PPO run publishes update 0 for the actors."""
        if self._started:
            return
        self._started = True
        restored = self.deps.checkpoints.restore(self.device)
        if restored is not None:
            self.runtime = self._build(saved_features(restored.state))
            self.runtime.raw.load_state_dict(model_state(restored.state))
            self.runtime.optimizer.load_state_dict(restored.state[StateKey.OPTIMIZER])
            restore_rng(restored.state)
            self.progress = restored.progress
            if self.progress.stage is not self.stage:
                raise ValueError(f"the run is in stage {self.progress.stage}, not {self.stage}")
            self.cursor = restored.cursor
            self.summary.resumed_from = restored.checkpoint_id
            return
        if self.init_from is not None:
            source = load_checkpoint(self.init_from, self.device)
            self.runtime = self._build(saved_features(source.state))
            self.runtime.raw.load_state_dict(model_state(source.state))
            self.progress = replace(self.progress, parent=source.checkpoint_id)
        if self.stage is Stage.PPO:
            self._checkpoint(full=True, tags=(), past_pool=False)

    def run(self) -> Summary:
        self.start()
        last_full = self.deps.clock.now()
        last_full_games = self.progress.games
        updates = 0
        every = self.config.checkpoint.publish_every_updates
        while True:
            collected = self._collect()
            trained = collected is not None and bool(collected.episodes)
            if collected is not None and trained:
                self._train(collected)
                updates += 1
            elif collected is not None:
                self._consume(collected)
            # The actors read the cursor of the published checkpoint. Shards the learner consumed
            # without training count against their throttle until it is published again.
            consumed_only = self.stage is Stage.PPO and collected is not None and not trained
            stopping = self._stopping(collected, updates)
            tags, past_pool = self._crossed(last_full_games)
            interval = self.deps.clock.now() - last_full >= self.config.checkpoint.interval_seconds
            full = stopping or interval or bool(tags) or past_pool
            if stopping:
                tags = (*tags, *FINAL_TAGS[self.stage])
            publish = self.stage is Stage.PPO and trained and updates % every == 0
            if full and self._fully_saved() and not consumed_only:
                self.deps.checkpoints.add_tags(self.summary.checkpoints[-1], tags)
            elif full or publish or consumed_only:
                self._checkpoint(full=full, tags=tags, past_pool=past_pool)
            if full:
                last_full = self.deps.clock.now()
                last_full_games = self.progress.games
            if stopping:
                self.summary.final = self.progress
                return self.summary

    def _fully_saved(self) -> bool:
        """True when the newest checkpoint of this process is full and holds this update."""
        if not self.summary.checkpoints:
            return False
        newest = self.summary.checkpoints[-1]
        return newest.full and newest.update == self.progress.update

    def _stopping(self, collected: Collected | None, updates: int) -> bool:
        rules = self.rules
        return (
            collected is None
            or self.deps.should_stop()
            or (rules.max_updates is not None and updates >= rules.max_updates)
            or (rules.target_games is not None and self.progress.games >= rules.target_games)
        )

    def _crossed(self, since_games: int) -> tuple[tuple[str, ...], bool]:
        games = self.progress.games
        if self.stage is not Stage.PPO:
            return (), False
        tags = tuple(
            tag for mark, tag in self.config.checkpoint.milestones if since_games < mark <= games
        )
        every = self.config.checkpoint.past_pool_games
        return tags, games // every > since_games // every

    def _target_rows(self) -> int:
        if self.stage is Stage.CLONING:
            return self.config.bc.pass_batch
        return self.config.ppo.update_batch

    def _accept(self, shard: LoadedShard) -> list[Episode]:
        if self.stage is Stage.CLONING:
            return list(shard.episodes)
        accepted = []
        for episode in shard.episodes:
            version = episode.policy_version
            lag = self.progress.update - (version if version is not None else 0)
            if 0 <= lag <= self.config.ppo.max_lag:
                accepted.append(episode)
            else:
                self.counters.add(Count.STALE_EPISODES)
                self.counters.add(Count.STALE_DECISIONS, episode.length)
        return accepted

    def _collect(self) -> Collected | None:
        """Whole shards holding at least the target rows, fewer once no shard has arrived for
        `STARVED_SECONDS` or the run goes idle, or None when it is idle with nothing held."""
        clock = self.deps.clock
        shards: list[LoadedShard] = []
        episodes: list[Episode] = []
        held: set[ShardKey] = set()
        arrived = clock.now()
        reported = arrived
        target = self._target_rows()
        while _rows(episodes) < target:
            pending = self.feed.pending(self.cursor, held)
            if not pending:
                now = clock.now()
                if self.deps.should_stop() or self._idle(arrived):
                    break
                if held and now - arrived >= STARVED_SECONDS:
                    LOG.warning(
                        "no shard arrived for %.0f s; using %d held shards with %d of %d rows",
                        now - arrived,
                        len(held),
                        _rows(episodes),
                        target,
                    )
                    break
                if now - reported >= WAIT_REPORT_SECONDS:
                    self._report_wait(now - arrived, len(held), _rows(episodes), target)
                    reported = now
                clock.sleep(self.config.checkpoint.poll_seconds)
                continue
            arrived = clock.now()
            for key in pending:
                held.add(key)
                shard = self.feed.load(key)
                if shard is None:
                    self.cursor.mark(key)
                    continue
                shards.append(shard)
                episodes.extend(self._accept(shard))
                if _rows(episodes) >= target:
                    break
        if not held:
            return None
        return Collected(tuple(shards), tuple(episodes))

    def _report_wait(self, waited: float, held: int, rows: int, target: int) -> None:
        LOG.warning(
            "waiting %.0f s for shards at update %d: %d held, %d of %d rows",
            waited,
            self.progress.update,
            held,
            rows,
            target,
        )
        if self.deps.sink is None:
            return
        values = {
            "WaitingForShardsSeconds": waited,
            "HeldShards": float(held),
            "HeldRows": float(rows),
            "PolicyVersion": float(self.progress.update),
        }
        self.deps.sink.emit(
            values | {name: float(count) for name, count in self.counters.values.items()}
        )

    def _idle(self, since: float) -> bool:
        limit = self.rules.idle_seconds
        return limit is not None and self.deps.clock.now() - since >= limit

    def _train(self, collected: Collected) -> None:
        episodes = collected.episodes
        stats: UpdateStats | BcStats
        if self.stage is Stage.CLONING:
            stats = bc_pass(self.runtime, episodes, self.config.bc, self.rng)
            steps = stats.steps
        else:
            stats = ppo_update(self.runtime, episodes, self.config.ppo, self.rng)
            steps = 1
        self._consume(collected)
        self.counters.add(Count.EPISODES, len(episodes))
        self.counters.add(Count.DECISIONS, collected.decisions)
        self.counters.add(Count.GAMES, collected.games)
        self.progress = replace(
            self.progress,
            update=self.progress.update + steps,
            games=self.progress.games + collected.games,
            decisions=self.progress.decisions + collected.decisions,
        )
        self.engine_commit = collected.engine_commit or self.engine_commit
        self.sample = _sample(episodes, self.config.checkpoint.parity_rows)
        self.summary.records.append(
            UpdateRecord(
                self.progress.update,
                tuple(shard.key for shard in collected.shards),
                collected.decisions,
                collected.games,
                stats.decisions_per_second,
            )
        )
        self._emit(stats)

    def _consume(self, collected: Collected) -> None:
        for shard in collected.shards:
            self.cursor.mark(shard.key)
        self.counters.add(Count.SHARDS, len(collected.shards))

    def _emit(self, stats: UpdateStats | BcStats) -> None:
        if self.deps.sink is None:
            return
        values: dict[str, float] = {
            "TrainedDecisionsPerSecond": stats.decisions_per_second,
            "PolicyVersion": float(self.progress.update),
            "Games": float(self.progress.games),
        }
        if isinstance(stats, UpdateStats):
            values |= {
                "PolicyLoss": stats.policy_loss,
                "ValueLoss": stats.value_loss,
                "Entropy": stats.entropy,
                "ApproxKl": stats.approx_kl,
                "ClipFraction": stats.clip_fraction,
                "MeanRho": stats.mean_rho,
            }
            for decile, (clip, rho) in enumerate(
                zip(stats.clip_fraction_by_decile, stats.mean_rho_by_decile, strict=True)
            ):
                values[f"ClipFractionDecile{decile}"] = clip
                values[f"MeanRhoDecile{decile}"] = rho
        else:
            values |= {
                "CrossEntropy": stats.cross_entropy,
                "ValueLoss": stats.value_loss,
                "Accuracy": stats.accuracy,
            }
        values |= {name: float(count) for name, count in self.counters.values.items()}
        self.deps.sink.emit(values)

    def _checkpoint(self, full: bool, tags: tuple[str, ...], past_pool: bool) -> None:
        snapshot = Snapshot(
            model=self.runtime.raw,
            optimizer=self.runtime.optimizer,
            progress=self.progress,
            cursor=self.cursor.copy(),
            config=self.config,
            engine_commit=self.engine_commit,
            tags=tags,
            past_pool=past_pool,
            full=full,
        )
        written = self.deps.checkpoints.write(snapshot, self.deps.gates, self.sample)
        self.summary.checkpoints.append(written)
        self.progress = replace(self.progress, parent=written.checkpoint_id)


def _rows(episodes: list[Episode]) -> int:
    return sum(episode.length for episode in episodes)


def _sample(episodes: tuple[Episode, ...], rows: int) -> Padded:
    index = FlatIndex.of(episodes)
    picked = np.arange(min(rows, len(index)), dtype=np.int64)
    return gather(episodes, index.minibatch(picked).selections)
