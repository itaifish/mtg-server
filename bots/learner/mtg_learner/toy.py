"""A learnable toy task that writes contract shards, for the CPU smoke run and the tests.

Each game has `steps` decisions with `cands` candidates each. One candidate per decision is
marked good in its `life_paid` slot. The game is a win when at least `wins_at` picks are good,
and a loss otherwise. A uniform random policy wins about 16% of games at the defaults.
"""

from __future__ import annotations

import io
import os
import uuid
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import UTC, datetime
from pathlib import Path
from typing import Protocol

import numpy as np
import onnxruntime as ort
from mtg_contract.batch import observations_to_batch
from mtg_contract.columnar import collate_batch
from mtg_contract.episode import (
    BotOpponent,
    CheckpointId,
    ClonedSteps,
    Decision,
    Episode,
    EpisodeEnd,
    EpisodeGame,
    PolicyStep,
    PolicySteps,
    Steps,
)
from mtg_contract.labels import PrivilegedLabels
from mtg_contract.metadata import ShardMetadata
from mtg_contract.sampling import masked_log_softmax, sample
from mtg_contract.shard import write_shard
from mtg_contract.spec import slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

from mtg_learner.batch import PADDED_FIELDS
from mtg_learner.shards import DAY_FORMAT, SHARD_SUFFIX

GOOD_SLOT = "life_paid"
INDEX_SLOT = "index"
TURN_SLOT = "turn"
LINK_SLOTS = ("link", "link_second")
GLOBAL_TOKEN = "global"
DECISION_KIND = "priority_action"
CAND_KIND = "pass_priority"
TOY_LIST_HASH = bytes(spec().constants.LIST_SHA256_BYTES)
TOY_LABELS = PrivilegedLabels(TOY_LIST_HASH, TOY_LIST_HASH, None, None)
TOY_OPPONENT = BotOpponent("toy", "1")
TOY_ENGINE = "toy"
ORT_PROVIDERS = ("CPUExecutionProvider",)
SEAT_PLAY = 0
TEMP_SUFFIX = ".partial"


@dataclass(frozen=True)
class ToyTask:
    steps: int = 3
    cands: int = 4
    wins_at: int = 2

    def end(self, good_picks: int) -> EpisodeEnd:
        return EpisodeEnd.WIN if good_picks >= self.wins_at else EpisodeEnd.LOSS


def _global_token(step: int) -> Token:
    contract = spec()
    cat = [0] * contract.constants.F_CAT
    cat[slot(contract.cat_slots, "token_type").start] = contract.code("token_type", GLOBAL_TOKEN)
    for name in LINK_SLOTS:
        cat[slot(contract.cat_slots, name).start] = contract.constants.NO_REF
    num = [0.0] * contract.constants.F_NUM
    num[slot(contract.num_slots, TURN_SLOT).start] = float(step)
    return Token(tuple(cat), tuple(num))


def observation(task: ToyTask, step: int, good: int) -> ObsRow:
    contract = spec()
    kind = contract.code("cand_kind", CAND_KIND)
    candidates = []
    for index in range(task.cands):
        num = [0.0] * contract.constants.CAND_NUM
        num[slot(contract.cand_num_slots, INDEX_SLOT).start] = float(index)
        num[slot(contract.cand_num_slots, GOOD_SLOT).start] = float(index == good)
        candidates.append(EncodedCandidate(kind, None, (None, None), tuple(num)))
    return ObsRow((_global_token(step),), tuple(candidates))


@dataclass(frozen=True)
class Choice:
    action: int
    logp: float
    value: float | None


class ToyPolicy(Protocol):
    def act(self, rows: Sequence[ObsRow], uniforms: Sequence[float]) -> list[Choice]: ...


class OraclePolicy:
    """Always picks the good candidate, as the purposeful bot does for cloning."""

    def act(self, rows: Sequence[ObsRow], uniforms: Sequence[float]) -> list[Choice]:
        del uniforms
        start = slot(spec().cand_num_slots, GOOD_SLOT).start
        return [
            Choice(next(i for i, c in enumerate(row.candidates) if c.num[start] > 0), 0.0, None)
            for row in rows
        ]


class UniformPolicy:
    def act(self, rows: Sequence[ObsRow], uniforms: Sequence[float]) -> list[Choice]:
        choices = []
        for row, uniform in zip(rows, uniforms, strict=True):
            count = len(row.candidates)
            choices.append(
                Choice(min(int(uniform * count), count - 1), -float(np.log(count)), None)
            )
        return choices


class OnnxPolicy:
    """Samples from an exported `policy.onnx` the way the inference service does."""

    def __init__(self, path: Path) -> None:
        self.session = ort.InferenceSession(str(path), providers=list(ORT_PROVIDERS))

    def act(self, rows: Sequence[ObsRow], uniforms: Sequence[float]) -> list[Choice]:
        padded = collate_batch(observations_to_batch(rows))
        feeds = {name: getattr(padded, name) for name in PADDED_FIELDS}
        logits, values = self.session.run(None, feeds)
        choices = []
        for row in range(len(rows)):
            legal = padded.cand_mask[row].tolist()
            log_probs = masked_log_softmax(np.asarray(logits[row]).tolist(), legal)
            action = sample(log_probs, legal, uniforms[row])
            choices.append(Choice(action, log_probs[action], float(values[row])))
        return choices


@dataclass(frozen=True)
class Played:
    episodes: tuple[Episode, ...]
    wins: int


def play(
    task: ToyTask,
    policy: ToyPolicy,
    games: int,
    rng: np.random.Generator,
    checkpoint: CheckpointId | None,
) -> Played:
    """Plays `games` games in lockstep. `checkpoint` None writes cloning episodes."""
    goods = rng.integers(0, task.cands, size=(games, task.steps))
    rows = [
        [observation(task, step, int(goods[g, step])) for step in range(task.steps)]
        for g in range(games)
    ]
    choices: list[list[Choice]] = [[] for _ in range(games)]
    for step in range(task.steps):
        picked = policy.act([rows[g][step] for g in range(games)], rng.random(games).tolist())
        for game, choice in enumerate(picked):
            choices[game].append(choice)
    episodes = []
    wins = 0
    for game in range(games):
        good_picks = sum(
            int(choice.action == goods[game, step]) for step, choice in enumerate(choices[game])
        )
        end = task.end(good_picks)
        wins += int(end is EpisodeEnd.WIN)
        decisions = tuple(
            Decision(
                step, 1, spec().code("decision_kind", DECISION_KIND), rows[game][step], c.action
            )
            for step, c in enumerate(choices[game])
        )
        steps: Steps = (
            ClonedSteps(decisions)
            if checkpoint is None
            else PolicySteps(
                checkpoint,
                tuple(
                    PolicyStep(d, c.logp, c.value)
                    for d, c in zip(decisions, choices[game], strict=True)
                ),
            )
        )
        identity = EpisodeGame(
            uuid.uuid4().bytes,
            int(rng.integers(1 << 62)),
            int(rng.integers(1 << 62)),
            SEAT_PLAY,
            TOY_LABELS,
            TOY_OPPONENT,
        )
        episodes.append(Episode(identity, steps, end))
    return Played(tuple(episodes), wins)


@dataclass
class ShardWriter:
    """Writes shards the way an actor lays them out, each file appearing atomically."""

    root: Path
    run_id: str
    actor_id: str
    mode: str
    seq: int = 0

    def write(self, episodes: Sequence[Episode]) -> Path:
        metadata = ShardMetadata(TOY_ENGINE, 0, self.run_id, self.actor_id, self.mode)
        sink = io.BytesIO()
        write_shard(sink, metadata, episodes)
        day = datetime.now(UTC).strftime(DAY_FORMAT)
        path = self.root / day / f"{self.actor_id}-{self.seq}{SHARD_SUFFIX}"
        path.parent.mkdir(parents=True, exist_ok=True)
        temp = path.with_name(path.name + TEMP_SUFFIX)
        temp.write_bytes(sink.getvalue())
        os.replace(temp, path)
        self.seq += 1
        return path
