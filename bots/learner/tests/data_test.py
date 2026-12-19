"""The feed rejects and counts shards it cannot use, and skips consumed ones."""

import io
from pathlib import Path

import pyarrow as pa
import pytest
from conftest import write_cloning_shards, write_policy_shards
from mtg_contract.names import StampKey
from pyarrow import ipc

from mtg_learner.cursor import ShardCursor
from mtg_learner.data import Mode, ShardFeed
from mtg_learner.metrics import Count, Counters
from mtg_learner.shards import LocalShardStore, ShardKey

OTHER_VERSION = b"999"


def _restamp(path: Path, key: StampKey, value: bytes) -> None:
    reader = ipc.open_stream(pa.py_buffer(path.read_bytes()))
    metadata = dict(reader.schema.metadata or {}) | {key.value.encode(): value}
    schema = reader.schema.with_metadata(metadata)
    sink = io.BytesIO()
    with ipc.new_stream(sink, schema, options=ipc.IpcWriteOptions(compression="zstd")) as writer:
        for batch in reader:
            writer.write_batch(batch.replace_schema_metadata(metadata))
    path.write_bytes(sink.getvalue())


def _feed(root: Path, mode: Mode) -> tuple[ShardFeed, Counters]:
    counters = Counters()
    return ShardFeed(LocalShardStore(root), mode, counters), counters


def _load_all(feed: ShardFeed) -> list[object]:
    return [feed.load(key) for key in feed.pending(ShardCursor(), set())]


@pytest.mark.parametrize("stamp_key", [StampKey.SCHEMA_VERSION, StampKey.ENCODER_VERSION])
def test_a_shard_with_another_version_is_rejected_and_counted(
    tmp_path: Path, stamp_key: StampKey
) -> None:
    good, bad = write_policy_shards(tmp_path, "run", 2)
    _restamp(bad, stamp_key, OTHER_VERSION)
    feed, counters = _feed(tmp_path, Mode.POLICY)
    loaded = _load_all(feed)
    assert loaded[0] is not None and loaded[1] is None
    assert counters.get(Count.REJECTED_STAMP) == 1
    assert good.exists()


def test_a_shard_of_the_other_mode_is_rejected(tmp_path: Path) -> None:
    write_cloning_shards(tmp_path, "run", 1)
    feed, counters = _feed(tmp_path, Mode.POLICY)
    assert _load_all(feed) == [None]
    assert counters.get(Count.REJECTED_MODE) == 1


def test_corrupt_bytes_and_malformed_keys_are_counted(tmp_path: Path) -> None:
    path = write_policy_shards(tmp_path, "run", 1)[0]
    path.write_bytes(path.read_bytes()[:100])
    (path.parent / "not-a-shard.arrows").write_bytes(b"x")
    feed, counters = _feed(tmp_path, Mode.POLICY)
    assert _load_all(feed) == [None]
    assert counters.get(Count.MALFORMED_KEYS) == 1
    assert counters.get(Count.REJECTED_CORRUPT) + counters.get(Count.REJECTED_SCHEMA) == 1


def test_consumed_and_held_shards_are_not_pending(tmp_path: Path) -> None:
    paths = write_policy_shards(tmp_path, "run", 3)
    keys = [ShardKey.parse(path.relative_to(tmp_path).as_posix()) for path in paths]
    feed, _ = _feed(tmp_path, Mode.POLICY)
    cursor = ShardCursor()
    assert keys[0] is not None and keys[1] is not None
    cursor.mark(keys[0])
    assert feed.pending(cursor, {keys[1]}) == [keys[2]]
