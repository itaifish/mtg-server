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
    """One episode is one seat of one game, and one row is one non-forced decision.

    The seat-cells name preset decks, so an episode where either list is not a preset counts
    in `sampled_episodes` and `sampled_turn_caps` only.
    """

    shards: int = 0
    decisions: int = 0
    episodes: Counter[SeatKey] = field(default_factory=Counter)
    turn_caps: Counter[SeatKey] = field(default_factory=Counter)
    sampled_episodes: int = 0
    sampled_turn_caps: int = 0
    game_ids: set[bytes] = field(default_factory=set)

    @property
    def games(self) -> int:
        """Both seats of one game share its episode id, so each id is one game."""
        return len(self.game_ids)


def _first(batch: pa.RecordBatch, name: ColumnName) -> int:
    return int(batch.column(name.value)[0].as_py())


def _preset(batch: pa.RecordBatch, name: ColumnName) -> int | None:
    value = batch.column(name.value)[0].as_py()
    return None if value is None else int(value)


def _key(batch: pa.RecordBatch) -> SeatKey | None:
    seat = Seat(_first(batch, ColumnName.SEAT))
    deck = _preset(batch, ColumnName.PRESET_DECK_ID)
    opponent = _preset(batch, ColumnName.OPPONENT_PRESET_DECK_ID)
    if deck is None or opponent is None:
        return None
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
            capped = bool(batch.column(ColumnName.TURN_CAP.value)[-1].as_py())
            counts.game_ids.add(bytes(batch.column(ColumnName.EPISODE_ID.value)[0].as_py()))
            if key is None:
                counts.sampled_episodes += 1
                counts.sampled_turn_caps += capped
                continue
            counts.episodes[key] += 1
            counts.turn_caps[key] += capped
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
