import io

import pytest
from golden import GoldenShard, read_fixture, shards, write_fixture

from mtg_contract.shard import ShardReader, write_shard

SHARDS = shards()


@pytest.mark.parametrize("shard", SHARDS, ids=[shard.name for shard in SHARDS])
def test_golden_shards_match_in_both_languages(shard: GoldenShard) -> None:
    """Both languages' shards decode to the goldens. Compressed bytes are not pinned."""
    sink = io.BytesIO()
    write_shard(sink, shard.metadata, shard.episodes)
    data = sink.getvalue()
    write_fixture(f"{shard.name}.python.arrows", data)
    assert tuple(ShardReader(io.BytesIO(data))) == shard.episodes
    assert tuple(ShardReader(io.BytesIO(read_fixture(f"{shard.name}.python.arrows")))) == (
        shard.episodes
    )

    rust = ShardReader(io.BytesIO(read_fixture(f"{shard.name}.rust.arrows")))
    assert rust.metadata == shard.metadata
    assert tuple(rust) == shard.episodes
