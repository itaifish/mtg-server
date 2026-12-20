"""Lists the shards after the cursor, reads them, and rejects and counts the ones the learner
cannot use."""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum

import pyarrow as pa
from mtg_contract.columnar import trajectory_arrays
from mtg_contract.ids import LockMismatchError, TableMismatchError
from mtg_contract.metadata import ShardMetadata
from mtg_contract.names import ColumnName
from mtg_contract.stamp import VersionMismatchError
from pyarrow import ipc

from mtg_learner.batch import Episode, make_episode
from mtg_learner.cursor import ShardCursor
from mtg_learner.metrics import Count, Counters
from mtg_learner.shards import ShardKey, ShardStore, day_before


class Mode(Enum):
    """Which shard modes a stage trains on. Cloning rows carry no behavior probability."""

    CLONING = frozenset({"bc"})
    POLICY = frozenset({"selfplay", "probe"})

    @property
    def modes(self) -> frozenset[str]:
        modes: frozenset[str] = self.value
        return modes

    @property
    def cloning(self) -> bool:
        return self is Mode.CLONING


class RejectedShardError(Exception):
    def __init__(self, count: Count, detail: str) -> None:
        super().__init__(detail)
        self.count = count


REJECTIONS: tuple[tuple[type[Exception], Count], ...] = (
    (RejectedShardError, Count.REJECTED_MODE),
    (VersionMismatchError, Count.REJECTED_STAMP),
    (TableMismatchError, Count.REJECTED_STAMP),
    (LockMismatchError, Count.REJECTED_STAMP),
    (pa.ArrowInvalid, Count.REJECTED_CORRUPT),
    (ValueError, Count.REJECTED_SCHEMA),
    (TypeError, Count.REJECTED_SCHEMA),
)


def _rejection(error: Exception) -> Count:
    if isinstance(error, RejectedShardError):
        return error.count
    for kind, count in REJECTIONS:
        if isinstance(error, kind):
            return count
    raise error


@dataclass(frozen=True)
class LoadedShard:
    key: ShardKey
    metadata: ShardMetadata
    episodes: tuple[Episode, ...]


def _check_episode(episode: Episode, mode: Mode) -> None:
    cloned = episode.arrays.behavior_logp is None
    if cloned != mode.cloning or (episode.policy_version is None) != mode.cloning:
        raise RejectedShardError(Count.REJECTED_MODE, "an episode does not match its shard mode")


def decode_shard(key: ShardKey, data: bytes, mode: Mode) -> LoadedShard:
    """Reads one shard. Raises on any shard the learner must reject."""
    reader = ipc.open_stream(pa.py_buffer(data))
    metadata = ShardMetadata.from_map(reader.schema.metadata or {})
    if metadata.mode not in mode.modes:
        raise RejectedShardError(Count.REJECTED_MODE, f"mode {metadata.mode!r}")
    episodes = []
    for batch in reader:
        episode = make_episode(
            trajectory_arrays(batch),
            bytes(batch.column(ColumnName.EPISODE_ID.value)[0].as_py()),
            int(batch.column(ColumnName.SEAT.value)[0].as_py()),
        )
        _check_episode(episode, mode)
        episodes.append(episode)
    return LoadedShard(key, metadata, tuple(episodes))


# The actor's `SEQUENCES_PER_START` in bots/bot/src/shard.rs. A shard's sequence number is the
# actor's start time in milliseconds times this, plus the shards that actor closed before it.
SEQUENCES_PER_START = 1_000_000


def _arrival_order(key: ShardKey) -> tuple[str, int, str, int]:
    return (key.day, key.seq % SEQUENCES_PER_START, key.actor_id, key.seq)


@dataclass
class ShardFeed:
    """Hands out unconsumed shards by day, then by each actor's shard number, then by actor. The
    caller marks a shard consumed in the cursor once the update that trained on it is complete.

    Key order would put every shard of actor `a` before any of actor `b` on the same day. When
    the actors write faster than the learner reads, the learner would then never reach `b`'s
    shards, and they would age past the lag limit. The raw sequence number has the same problem,
    because it starts at the actor's start time: an actor that started one millisecond later
    sorts after every shard of the earlier ones. Taking the count of shards the actor closed
    before actor id interleaves the actors, which each close a shard every 30 seconds.

    Listing starts one day before the oldest unconsumed shard of the last listing, so an S3
    listing does not grow with the run. A shard that lands in an older day folder after that
    is not seen until the learner restarts.
    """

    store: ShardStore
    mode: Mode
    counters: Counters
    _since_day: str | None = None
    _malformed: set[str] = field(default_factory=set)

    def pending(self, cursor: ShardCursor, skip: set[ShardKey]) -> list[ShardKey]:
        keys = []
        for raw in self.store.list_keys(self._since_day):
            key = ShardKey.parse(raw)
            if key is None:
                if raw not in self._malformed:
                    self._malformed.add(raw)
                    self.counters.add(Count.MALFORMED_KEYS)
                continue
            if not cursor.consumed(key) and key not in skip:
                keys.append(key)
        keys.sort(key=_arrival_order)
        if keys:
            self._since_day = day_before(keys[0].day)
        return keys

    def load(self, key: ShardKey) -> LoadedShard | None:
        """The shard, or None after counting why it was rejected."""
        try:
            return decode_shard(key, self.store.read(key.path), self.mode)
        except Exception as error:
            self.counters.add(_rejection(error))
            return None
