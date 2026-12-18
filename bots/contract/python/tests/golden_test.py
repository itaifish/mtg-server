import io

import pytest
from golden import FIXTURES, GoldenShard, assert_fixture, shards

from mtg_contract.shard import ShardReader, write_shard

SHARDS = shards()


@pytest.mark.parametrize("shard", SHARDS, ids=[shard.name for shard in SHARDS])
def test_golden_shards_match_in_both_languages(shard: GoldenShard) -> None:
    """Pins the Python shard bytes, then checks both languages' shards decode to the goldens."""
    sink = io.BytesIO()
    write_shard(sink, shard.metadata, shard.episodes)
    data = sink.getvalue()
    assert_fixture(f"{shard.name}.python.arrows", data)
    assert tuple(ShardReader(io.BytesIO(data))) == shard.episodes

    rust = ShardReader(io.BytesIO((FIXTURES / f"{shard.name}.rust.arrows").read_bytes()))
    assert rust.metadata == shard.metadata
    assert tuple(rust) == shard.episodes
