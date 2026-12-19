from dataclasses import fields
from pathlib import Path

import numpy as np
from conftest import write_policy_shards
from mtg_contract.batch import observations_to_batch
from mtg_contract.columnar import Padded, collate_batch
from mtg_contract.shard import ShardReader
from mtg_contract.tensors import ObsRow

from mtg_learner.batch import Episode, FlatIndex, gather
from mtg_learner.data import Mode, decode_shard
from mtg_learner.shards import ShardKey


def test_gathered_rows_equal_the_contract_collate_of_the_same_rows(tmp_path: Path) -> None:
    paths = write_policy_shards(tmp_path, "run", 2)
    episodes: list[Episode] = []
    observations: list[list[ObsRow]] = []
    for path in paths:
        key = ShardKey.parse(path.relative_to(tmp_path).as_posix())
        assert key is not None
        episodes.extend(decode_shard(key, path.read_bytes(), Mode.POLICY).episodes)
        with path.open("rb") as handle:
            observations.extend(
                [decision.obs for decision in episode.steps.decisions]
                for episode in ShardReader(handle)
            )
    index = FlatIndex.of(episodes)
    picked = np.array([0, 5, 6, 40, len(index) - 1], dtype=np.int64)
    batch = index.minibatch(picked)
    rows = [observations[int(index.episode[flat])][int(index.row[flat])] for flat in batch.flat]
    expected = collate_batch(observations_to_batch(rows))
    ours = gather(episodes, batch.selections)
    for entry in fields(Padded):
        np.testing.assert_array_equal(getattr(ours, entry.name), getattr(expected, entry.name))
    assert sorted(batch.flat.tolist()) == sorted(picked.tolist())


def test_the_flat_index_covers_every_row_once(tmp_path: Path) -> None:
    path = write_policy_shards(tmp_path, "run", 1)[0]
    key = ShardKey.parse(path.relative_to(tmp_path).as_posix())
    assert key is not None
    episodes = decode_shard(key, path.read_bytes(), Mode.POLICY).episodes
    index = FlatIndex.of(episodes)
    assert len(index) == sum(episode.length for episode in episodes)
    pairs = set(zip(index.episode.tolist(), index.row.tolist(), strict=True))
    assert len(pairs) == len(index)
