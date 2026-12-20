"""The learner reads a shard whose part table is a prefix of the build's and rejects one whose
part rows are numbered another way, since a candidate names its part by row."""

from pathlib import Path

from conftest import restamp, write_policy_shards
from mtg_contract.names import StampKey
from mtg_contract.parts import part_table
from mtg_contract.stamp import Stamp

from mtg_learner.cursor import ShardCursor
from mtg_learner.data import Mode, ShardFeed
from mtg_learner.metrics import Count, Counters
from mtg_learner.shards import LocalShardStore

OLDER_PARTS = 10


def _restamp_parts(path: Path, rows: int, sha256: str) -> None:
    restamp(path, StampKey.CARD_PARTS_ROWS, str(rows).encode())
    restamp(path, StampKey.CARD_PARTS_SHA256, sha256.encode())


def test_a_prefix_part_table_is_read_and_a_renumbered_one_is_rejected(tmp_path: Path) -> None:
    prefix, renumbered = write_policy_shards(tmp_path, "run", 2)
    older = part_table().prefix_stamp(OLDER_PARTS)
    _restamp_parts(prefix, older.rows, older.sha256)
    _restamp_parts(renumbered, older.rows, Stamp.local().card_parts.sha256)
    counters = Counters()
    feed = ShardFeed(LocalShardStore(tmp_path), Mode.POLICY, counters)
    loaded = [feed.load(key) for key in feed.pending(ShardCursor(), set())]
    assert loaded[0] is not None and loaded[1] is None
    assert counters.get(Count.REJECTED_STAMP) == 1
