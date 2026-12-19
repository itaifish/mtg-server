"""Decision and turn-cap counts from trajectory shards, without decoding observations."""

from collections import Counter
from collections.abc import Iterable
from dataclasses import dataclass, field
from pathlib import Path

import pyarrow as pa
from mtg_contract.metadata import ShardMetadata
from mtg_contract.names import ColumnName
from pyarrow import ipc

from mtg_eval.scores import Seat, SeatCell

SHARD_SUFFIX = ".arrows"


@dataclass(frozen=True)
class SeatKey:
    cell: SeatCell
    seat: Seat


@dataclass
class ShardCounts:
    """One episode is one seat of one game, and one row is one non-forced decision."""

    shards: int = 0
    decisions: int = 0
    episodes: Counter[SeatKey] = field(default_factory=Counter)
    turn_caps: Counter[SeatKey] = field(default_factory=Counter)


def _first(batch: pa.RecordBatch, name: ColumnName) -> int:
    return int(batch.column(name.value)[0].as_py())


def _key(batch: pa.RecordBatch) -> SeatKey:
    seat = Seat(_first(batch, ColumnName.SEAT))
    deck = _first(batch, ColumnName.DECK_ID)
    opponent = _first(batch, ColumnName.OPPONENT_DECK_ID)
    cell = SeatCell(deck, opponent) if seat is Seat.PLAY else SeatCell(opponent, deck)
    return SeatKey(cell, seat)


def count_shard(path: Path, counts: ShardCounts) -> None:
    """Rejects a shard whose stamp the local contract tables refuse."""
    with path.open("rb") as source:
        reader = ipc.open_stream(source)
        ShardMetadata.from_map(reader.schema.metadata or {})
        for batch in reader:
            if batch.num_rows == 0:
                continue
            key = _key(batch)
            counts.decisions += batch.num_rows
            counts.episodes[key] += 1
            counts.turn_caps[key] += bool(batch.column(ColumnName.TURN_CAP.value)[-1].as_py())
    counts.shards += 1


def shard_paths(roots: Iterable[Path]) -> list[Path]:
    """Every `.arrows` file under each root, or the root itself when it is a file."""
    paths: list[Path] = []
    for root in roots:
        paths.extend(sorted(root.rglob(f"*{SHARD_SUFFIX}")) if root.is_dir() else [root])
    return paths


def count_shards(roots: Iterable[Path]) -> ShardCounts:
    counts = ShardCounts()
    for path in shard_paths(roots):
        count_shard(path, counts)
    return counts
