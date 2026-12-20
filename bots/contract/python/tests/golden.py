"""Builds the golden episodes of `fixtures/golden_episodes.json`, as `tests/contract/fixtures.rs`
builds them in Rust, and reads and writes fixtures."""

import json
import os
from dataclasses import dataclass
from typing import Any

from mtg_contract.episode import (
    CheckpointId,
    ClonedSteps,
    Decision,
    Episode,
    EpisodeEnd,
    EpisodeGame,
    PolicyStep,
    PolicySteps,
    Steps,
    parse_opponent,
)
from mtg_contract.ids import deck_table, latest_deck
from mtg_contract.labels import PrivilegedLabels
from mtg_contract.metadata import ShardMetadata
from mtg_contract.spec import CONTRACT_DIR, Slot, slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

FIXTURES = CONTRACT_DIR / "fixtures"
GOLDEN = FIXTURES / "golden_episodes.json"
REGENERATE_VAR = "MTG_CONTRACT_REGENERATE"
LINK_SLOTS = ("link", "link_second")
ENDS = {
    "win": EpisodeEnd.WIN,
    "loss": EpisodeEnd.LOSS,
    "draw": EpisodeEnd.DRAW,
    "turn_cap": EpisodeEnd.TURN_CAP,
}


@dataclass(frozen=True)
class GoldenShard:
    name: str
    metadata: ShardMetadata
    episodes: tuple[Episode, ...]


def regenerating() -> bool:
    return bool(os.environ.get(REGENERATE_VAR))


def write_fixture(name: str, data: bytes) -> None:
    if regenerating():
        (FIXTURES / name).write_bytes(data)


def read_fixture(name: str) -> bytes:
    return (FIXTURES / name).read_bytes()


def assert_fixture(name: str, data: bytes) -> None:
    """Compares `data` with the committed fixture, or rewrites it when regenerating."""
    write_fixture(name, data)
    assert read_fixture(name) == data, f"{name} differs from the committed fixture"


def _fill(slots: tuple[Slot, ...], raw: dict[str, Any], out: list[float]) -> None:
    for name, value in raw.items():
        start = slot(slots, name).start
        values = value if isinstance(value, list) else [value]
        for offset, entry in enumerate(values):
            out[start + offset] = entry


def _token(raw: dict[str, Any]) -> Token:
    contract = spec()
    cat = [0] * contract.constants.F_CAT
    for name in LINK_SLOTS:
        cat[slot(contract.cat_slots, name).start] = contract.constants.NO_REF
    for name, value in raw["cat"].items():
        cat[slot(contract.cat_slots, name).start] = value
    num = [0.0] * contract.constants.F_NUM
    _fill(contract.num_slots, raw["num"], num)
    return Token(tuple(cat), tuple(num))


def _ref(code: int) -> int | None:
    return None if code == spec().constants.NO_REF else code


def _candidate(raw: dict[str, Any]) -> EncodedCandidate:
    num = [0.0] * spec().constants.CAND_NUM
    _fill(spec().cand_num_slots, raw["num"], num)
    return EncodedCandidate(
        spec().code("cand_kind", raw["kind"]),
        raw["card"],
        (_ref(raw["refs"][0]), _ref(raw["refs"][1])),
        tuple(num),
        part=raw.get("part", 0),
    )


def _obs(raw: dict[str, Any]) -> ObsRow:
    candidates = tuple(_candidate(entry) for entry in raw["candidates"])
    return ObsRow(tuple(_token(token) for token in raw["tokens"]), candidates)


def _preset(slug: str | None) -> int | None:
    return None if slug is None else latest_deck(deck_table(), slug)


def labels(raw: dict[str, Any]) -> PrivilegedLabels:
    return PrivilegedLabels(
        list_sha256=bytes.fromhex(raw["list_sha256"]),
        opponent_list_sha256=bytes.fromhex(raw["opponent_list_sha256"]),
        preset=_preset(raw["preset"]),
        opponent_preset=_preset(raw["opponent_preset"]),
    )


def episode(raw: dict[str, Any]) -> Episode:
    decisions = [
        Decision(
            step["game_step"],
            step["turn"],
            spec().code("decision_kind", step["decision_kind"]),
            _obs(step["obs"]),
            step["action"],
        )
        for step in raw["steps"]
    ]
    steps: Steps
    if raw["checkpoint"] is None:
        steps = ClonedSteps(tuple(decisions))
    else:
        steps = PolicySteps(
            CheckpointId.parse(raw["checkpoint"]),
            tuple(
                PolicyStep(decision, step["logp"], step["value"])
                for decision, step in zip(decisions, raw["steps"], strict=True)
            ),
        )
    game = EpisodeGame(
        id=bytes.fromhex(raw["id"]),
        game_seed=raw["game_seed"],
        policy_seed=raw["policy_seed"],
        seat=spec().code("seat", raw["seat"]),
        labels=labels(raw["labels"]),
        opponent=parse_opponent(raw["opponent"]),
    )
    return Episode(game, steps, ENDS[raw["end"]])


def shards() -> list[GoldenShard]:
    raw = json.loads(GOLDEN.read_text())
    return [
        GoldenShard(
            shard["name"],
            ShardMetadata(**shard["metadata"]),
            tuple(episode(entry) for entry in shard["episodes"]),
        )
        for shard in raw["shards"]
    ]


def golden_rows() -> list[ObsRow]:
    """Every observation row of the golden episodes, in file order."""
    return [
        decision.obs
        for shard in shards()
        for golden in shard.episodes
        for decision in golden.steps.decisions
    ]
