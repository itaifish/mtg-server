"""Pool Elo from every ladder a run has played, fitted with `mtg_eval`.

The fit is the Bradley-Terry ladder of `mtg_eval.elo`: the random bot is pinned at 500 on the
MTG Elo Project scale, intervals come from resampling seed bundles, and a game with an oracle
fault is left out. Each fit reads every ladder of the run, so an earlier target keeps gaining
games as later ladders play it.
"""

from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import asdict, dataclass
from datetime import datetime
from typing import Any

import pyarrow as pa
import pyarrow.parquet as pq
from mtg_eval.elo.ladder import fit_ladder
from mtg_eval.records import GameRecord, table_records

from mtg_ops.ladder import LADDER, checkpoint_label


@dataclass(frozen=True)
class PoolElo:
    """One player's rating with its 95% interval."""

    player: str
    elo: float
    low: float
    high: float

    def describe(self) -> str:
        return f"{self.elo:.0f} [{self.low:.0f}, {self.high:.0f}]"


@dataclass(frozen=True)
class RatingsEntry:
    """One line of `runs/<run>/ladder/ratings.jsonl`."""

    timestamp: str
    eval_id: str
    target: str
    games: int
    faulted: int
    ratings: tuple[PoolElo, ...]

    def target_rating(self) -> PoolElo:
        label = checkpoint_label(self.target)
        return next(rating for rating in self.ratings if rating.player == label)

    def to_json(self) -> str:
        raw = asdict(self) | {"ratings": [asdict(rating) for rating in self.ratings]}
        return json.dumps(raw, separators=(",", ":"))

    @classmethod
    def from_json(cls, text: str) -> RatingsEntry:
        raw: dict[str, Any] = json.loads(text)
        return cls(
            timestamp=str(raw["timestamp"]),
            eval_id=str(raw["eval_id"]),
            target=str(raw["target"]),
            games=int(raw["games"]),
            faulted=int(raw["faulted"]),
            ratings=tuple(PoolElo(**rating) for rating in raw["ratings"]),
        )


def parquet_records(body: bytes) -> list[GameRecord]:
    return table_records(pq.read_table(pa.BufferReader(body)))


def fit_ratings(
    records: Sequence[GameRecord], eval_id: str, target: str, at: datetime
) -> RatingsEntry:
    ladder = fit_ladder(records, LADDER.random_bot)
    return RatingsEntry(
        timestamp=at.isoformat(),
        eval_id=eval_id,
        target=target,
        games=ladder.games,
        faulted=sum(1 for record in records if record.faulted),
        ratings=tuple(
            PoolElo(player, rating.value, rating.low, rating.high)
            for player, rating in sorted(ladder.players.items())
        ),
    )
