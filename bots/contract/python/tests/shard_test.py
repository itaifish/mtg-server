from __future__ import annotations

import io
from typing import Any

import pyarrow as pa
import pytest
from golden import shards
from pyarrow import ipc

from mtg_contract.batch import (
    InconsistentColumnError,
    batch_to_episode,
    batch_to_observations,
    episode_to_batch,
    observations_to_batch,
)
from mtg_contract.ids import TableMismatchError
from mtg_contract.names import ColumnName, StampKey
from mtg_contract.schema import trajectory_schema
from mtg_contract.shard import ModeMismatchError, ShardReader, write_shard
from mtg_contract.stamp import VersionMismatchError

POLICY_SHARD, CLONING_SHARD = shards()


def _replace(batch: pa.RecordBatch, name: ColumnName, array: pa.Array[Any]) -> pa.RecordBatch:
    index = batch.schema.get_field_index(name.value)
    columns = list(batch.columns)
    columns[index] = array
    return pa.RecordBatch.from_arrays(columns, schema=batch.schema)


def _stale_shard(key: StampKey, value: bytes) -> bytes:
    metadata = POLICY_SHARD.metadata.to_map()
    metadata[key.value.encode()] = value
    sink = io.BytesIO()
    with ipc.new_stream(sink, trajectory_schema().with_metadata(metadata)):
        pass
    return sink.getvalue()


def test_every_golden_episode_round_trips_through_a_batch() -> None:
    for shard in (POLICY_SHARD, CLONING_SHARD):
        for episode in shard.episodes:
            assert batch_to_episode(episode_to_batch(episode)) == episode


def test_observation_batches_round_trip() -> None:
    rows = [decision.obs for decision in POLICY_SHARD.episodes[0].steps.decisions]
    assert batch_to_observations(observations_to_batch(rows)) == rows


def test_cloning_rows_have_no_policy_version() -> None:
    batch = episode_to_batch(CLONING_SHARD.episodes[0])
    assert batch.column(ColumnName.POLICY_VERSION.value).null_count == batch.num_rows
    claimed = _replace(batch, ColumnName.POLICY_VERSION, pa.array([0, 0], type=pa.uint64()))
    with pytest.raises(InconsistentColumnError, match="policy_version"):
        batch_to_episode(claimed)


def test_a_shard_refuses_episodes_of_another_mode() -> None:
    with pytest.raises(ModeMismatchError):
        write_shard(io.BytesIO(), POLICY_SHARD.metadata, CLONING_SHARD.episodes)


def test_a_shard_with_another_stamp_is_rejected() -> None:
    with pytest.raises(VersionMismatchError):
        ShardReader(io.BytesIO(_stale_shard(StampKey.ENCODER_VERSION, b"1")))
    with pytest.raises(TableMismatchError):
        ShardReader(io.BytesIO(_stale_shard(StampKey.CARD_TABLE_SHA256, b"renumbered")))


def test_batches_that_disagree_with_themselves_are_rejected() -> None:
    batch = episode_to_batch(POLICY_SHARD.episodes[0])
    rows = batch.num_rows
    with pytest.raises(InconsistentColumnError, match="terminal"):
        batch_to_episode(_replace(batch, ColumnName.TERMINAL, pa.array([True] * rows)))
    skipped = pa.array([row * 2 for row in range(rows)], type=pa.uint32())
    with pytest.raises(InconsistentColumnError, match="step"):
        batch_to_episode(_replace(batch, ColumnName.STEP, skipped))
    both = pa.array([row == rows - 1 for row in range(rows)])
    with pytest.raises(ValueError, match="not a valid end"):
        batch_to_episode(_replace(batch, ColumnName.TURN_CAP, both))
    flat = pa.array([3] * rows, type=pa.uint32())
    with pytest.raises(ValueError, match="game_step"):
        batch_to_episode(_replace(batch, ColumnName.GAME_STEP, flat))
