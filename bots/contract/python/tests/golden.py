"""Builds the golden episodes of `fixtures/golden_episodes.json`, as `tests/contract/fixtures.rs`
builds them in Rust, and pins fixture bytes."""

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
)
from mtg_contract.ids import deck_table
from mtg_contract.metadata import ShardMetadata
from mtg_contract.spec import CONTRACT_DIR, slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

FIXTURES = CONTRACT_DIR / "fixtures"
GOLDEN = FIXTURES / "golden_episodes.json"
REGENERATE_VAR = "MTG_CONTRACT_REGENERATE"
ENDS = {
    "win": EpisodeEnd.WIN,
    "loss": EpisodeEnd.LOSS,
    "draw": EpisodeEnd.DRAW,
    "truncated": EpisodeEnd.TRUNCATED,
}


@dataclass(frozen=True)
class GoldenShard:
    name: str
    metadata: ShardMetadata
    episodes: tuple[Episode, ...]


def assert_fixture(name: str, data: bytes) -> None:
    """Compares `data` with the committed fixture, or rewrites it when regenerating."""
    path = FIXTURES / name
    if os.environ.get(REGENERATE_VAR):
        path.write_bytes(data)
    assert path.read_bytes() == data, f"{name} differs from the committed fixture"


def _token(raw: dict[str, Any]) -> Token:
    contract = spec()
    cat = [0] * contract.constants.F_CAT
    num = [0.0] * contract.constants.F_NUM
    for name, value in raw["cat"].items():
        cat[slot(contract.cat_slots, name).start] = value
    for name, value in raw["num"].items():
        start = slot(contract.num_slots, name).start
        values = value if isinstance(value, list) else [value]
        for offset, entry in enumerate(values):
            num[start + offset] = entry
    return Token(tuple(cat), tuple(num))


def _ref(code: int) -> int | None:
    return None if code == spec().constants.NO_REF else code


def _obs(raw: dict[str, Any], deck: int) -> ObsRow:
    candidates = tuple(
        EncodedCandidate(
            spec().code("cand_kind", entry["kind"]),
            (_ref(entry["refs"][0]), _ref(entry["refs"][1])),
            tuple(entry["num"]),
        )
        for entry in raw["candidates"]
    )
    return ObsRow(deck, tuple(_token(token) for token in raw["tokens"]), candidates)


def episode(raw: dict[str, Any]) -> Episode:
    deck = deck_table().id(raw["deck"])
    decisions = [
        Decision(
            step["turn"],
            spec().code("decision_kind", step["decision_kind"]),
            _obs(step["obs"], deck),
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
    opponent = raw["opponent_checkpoint"]
    game = EpisodeGame(
        id=bytes.fromhex(raw["id"]),
        seed=raw["seed"],
        seat=spec().code("seat", raw["seat"]),
        deck=deck,
        opponent_deck=deck_table().id(raw["opponent_deck"]),
        opponent_checkpoint=None if opponent is None else CheckpointId.parse(opponent),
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
