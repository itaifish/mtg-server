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
from mtg_contract.metadata import VersionMismatchError
from mtg_contract.names import ColumnName, MetadataKey
from mtg_contract.schema import trajectory_schema
from mtg_contract.shard import ModeMismatchError, ShardReader, write_shard

POLICY_SHARD, CLONING_SHARD = shards()


def _replace(batch: pa.RecordBatch, name: ColumnName, array: pa.Array[Any]) -> pa.RecordBatch:
    index = batch.schema.get_field_index(name.value)
    columns = list(batch.columns)
    columns[index] = array
    return pa.RecordBatch.from_arrays(columns, schema=batch.schema)


def test_every_golden_episode_round_trips_through_a_batch() -> None:
    for shard in (POLICY_SHARD, CLONING_SHARD):
        for episode in shard.episodes:
            assert batch_to_episode(episode_to_batch(episode)) == episode


def test_observation_batches_round_trip() -> None:
    rows = [decision.obs for decision in POLICY_SHARD.episodes[0].steps.decisions]
    assert batch_to_observations(observations_to_batch(rows)) == rows


def test_a_shard_refuses_episodes_of_another_mode() -> None:
    with pytest.raises(ModeMismatchError):
        write_shard(io.BytesIO(), POLICY_SHARD.metadata, CLONING_SHARD.episodes)


def test_a_shard_with_another_encoder_version_is_rejected() -> None:
    metadata = POLICY_SHARD.metadata.to_map()
    metadata[MetadataKey.ENCODER_VERSION.encode()] = b"stale"
    sink = io.BytesIO()
    with ipc.new_stream(sink, trajectory_schema().with_metadata(metadata)):
        pass
    with pytest.raises(VersionMismatchError):
        ShardReader(io.BytesIO(sink.getvalue()))


def test_batches_that_disagree_with_themselves_are_rejected() -> None:
    batch = episode_to_batch(POLICY_SHARD.episodes[0])
    early_end = _replace(batch, ColumnName.TERMINAL, pa.array([True, True]))
    with pytest.raises(InconsistentColumnError, match="terminal"):
        batch_to_episode(early_end)
    skipped_step = _replace(batch, ColumnName.STEP, pa.array([0, 2], type=pa.uint32()))
    with pytest.raises(InconsistentColumnError, match="step"):
        batch_to_episode(skipped_step)
    both_flags = _replace(batch, ColumnName.TRUNCATED, pa.array([False, True]))
    with pytest.raises(ValueError, match="not a valid end"):
        batch_to_episode(both_flags)
