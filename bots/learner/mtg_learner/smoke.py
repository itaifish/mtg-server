"""The CPU smoke run: the whole learner on the toy task, with an onnxruntime actor in the loop.

Each PPO round, the actor samples games from the policy `latest.json` names and writes one
shard. A fresh learner process state then resumes from `resume.json`, trains one update on that
shard and writes a full checkpoint, so every round also exercises resume. Behavior cloning runs
first, on oracle games, in a separate run.
"""

from __future__ import annotations

import json
from dataclasses import asdict, dataclass, replace
from pathlib import Path

import numpy as np
import torch
from mtg_contract.episode import CheckpointId

from mtg_learner.checkpoint import CheckpointStore, Stage
from mtg_learner.config import BcConfig, CheckpointConfig, ModelConfig, PpoConfig, RunConfig
from mtg_learner.loop import Learner, LoopDeps, Setup, StopRules, UpdateRecord
from mtg_learner.parity import POLICY_FILE, AllParity, OnnxRuntimeParity
from mtg_learner.shards import LocalShardStore
from mtg_learner.toy import (
    OnnxPolicy,
    OraclePolicy,
    ShardWriter,
    ToyPolicy,
    ToyTask,
    UniformPolicy,
    play,
)

SMOKE_MINIBATCH = 256
TINY_MODEL = ModelConfig(d_model=64, layers=1, heads=4, feed_forward=128, head_hidden=64)
RUNS = "runs"
SHARDS = "shards"
BC_RUN = "smoke-bc"
PPO_RUN = "smoke-ppo"
ACTOR = "smoke-actor"
REPORT_FILE = "smoke-report.json"
CLONING_MODE = "bc"
SELFPLAY_MODE = "selfplay"


@dataclass(frozen=True)
class SmokeOptions:
    work_dir: Path
    tiny: bool = False
    rounds: int = 12
    games_per_round: int = 1024
    eval_games: int = 2000
    bc_games: int = 4096
    seed: int = 0


@dataclass(frozen=True)
class SmokeReport:
    random_win_rate: float
    initial_win_rate: float
    final_win_rate: float
    bc_accuracy_win_rate: float
    ppo_decisions_per_second: float
    bc_decisions_per_second: float
    updates: int
    parameters: int


def _config(options: SmokeOptions, run_id: str, decisions: int) -> RunConfig:
    return RunConfig(
        run_id=run_id,
        model=TINY_MODEL if options.tiny else ModelConfig(),
        ppo=replace(PpoConfig(), update_batch=decisions, minibatch=SMOKE_MINIBATCH),
        bc=replace(BcConfig(), pass_batch=decisions, minibatch=SMOKE_MINIBATCH),
        checkpoint=replace(CheckpointConfig(), poll_seconds=0.0, parity_rows=64),
        seed=options.seed,
        bf16=False,
    )


def _deps(run_dir: Path, config: RunConfig) -> LoopDeps:
    return LoopDeps(
        store=LocalShardStore(run_dir / SHARDS),
        checkpoints=CheckpointStore(run_dir, config.run_id),
        gates=AllParity((OnnxRuntimeParity(),)),
    )


def _win_rate(task: ToyTask, policy: ToyPolicy, games: int, seed: int) -> float:
    played = play(task, policy, games, np.random.default_rng(seed), None)
    return played.wins / games


def _latest_policy(store: CheckpointStore) -> tuple[OnnxPolicy, CheckpointId]:
    latest = store.latest()
    if latest is None:
        raise RuntimeError("the learner published no checkpoint")
    path = store.path(latest.checkpoint_id) / POLICY_FILE
    return OnnxPolicy(path), CheckpointId.parse(latest.checkpoint_id)


def _rate(records: list[UpdateRecord]) -> float:
    return float(np.mean([record.decisions_per_second for record in records])) if records else 0.0


def _cloning(options: SmokeOptions, task: ToyTask, device: torch.device) -> tuple[float, float]:
    run_dir = options.work_dir / RUNS / BC_RUN
    config = _config(options, BC_RUN, options.bc_games * task.steps)
    rng = np.random.default_rng(options.seed)
    writer = ShardWriter(run_dir / SHARDS, BC_RUN, ACTOR, CLONING_MODE)
    writer.write(play(task, OraclePolicy(), options.bc_games, rng, None).episodes)
    deps = _deps(run_dir, config)
    rules = StopRules(idle_seconds=0.0)
    summary = Learner(Setup(config, Stage.CLONING, device, rules), deps).run()
    policy, _ = _latest_policy(deps.checkpoints)
    return _win_rate(task, policy, options.eval_games, options.seed + 1), _rate(summary.records)


def run_smoke(options: SmokeOptions, device: torch.device) -> SmokeReport:
    task = ToyTask()
    bc_rate, bc_speed = _cloning(options, task, device)
    run_dir = options.work_dir / RUNS / PPO_RUN
    config = _config(options, PPO_RUN, options.games_per_round * task.steps)
    deps = _deps(run_dir, config)
    writer = ShardWriter(run_dir / SHARDS, PPO_RUN, ACTOR, SELFPLAY_MODE)
    rng = np.random.default_rng(options.seed + 2)
    records: list[UpdateRecord] = []
    initial = 0.0
    parameters = 0
    for round_index in range(options.rounds):
        learner = Learner(Setup(config, Stage.PPO, device, StopRules(max_updates=1)), deps)
        parameters = sum(p.numel() for p in learner.runtime.raw.parameters())
        if round_index == 0:
            learner.start()
        policy, checkpoint = _latest_policy(deps.checkpoints)
        if round_index == 0:
            initial = _win_rate(task, policy, options.eval_games, options.seed + 1)
        writer.write(play(task, policy, options.games_per_round, rng, checkpoint).episodes)
        records.extend(learner.run().records)
    policy, _ = _latest_policy(deps.checkpoints)
    report = SmokeReport(
        random_win_rate=_win_rate(task, UniformPolicy(), options.eval_games, options.seed + 1),
        initial_win_rate=initial,
        final_win_rate=_win_rate(task, policy, options.eval_games, options.seed + 1),
        bc_accuracy_win_rate=bc_rate,
        ppo_decisions_per_second=_rate(records),
        bc_decisions_per_second=bc_speed,
        updates=len(records),
        parameters=parameters,
    )
    (options.work_dir / REPORT_FILE).write_text(json.dumps(asdict(report), indent=2))
    return report
