import io
import json
from dataclasses import fields

import numpy as np
from golden import golden_rows, read_fixture, shards

from mtg_contract.batch import episode_to_batch, observations_to_batch
from mtg_contract.columnar import Padded, collate_batch, read_shard_arrays, trajectory_arrays
from mtg_contract.shard import write_shard

COLLATE_FIXTURE = "collate.json"
CLONING_MODE = "bc"


def _padded() -> Padded:
    return collate_batch(observations_to_batch(golden_rows()))


def test_the_collate_matches_the_rust_fixture() -> None:
    expected = json.loads(read_fixture(COLLATE_FIXTURE))
    padded = _padded()
    size, tokens, candidates = expected["batch"], expected["tokens"], expected["candidates"]
    assert padded.token_mask.shape == (size, tokens)
    assert padded.cand_mask.shape == (size, candidates)
    for field in fields(Padded):
        ours = getattr(padded, field.name)
        theirs = np.asarray(expected[field.name], dtype=ours.dtype).reshape(ours.shape)
        np.testing.assert_array_equal(ours, theirs, err_msg=field.name)


def test_a_trajectory_batch_collates_like_its_observation_rows() -> None:
    episode = shards()[0].episodes[0]
    arrays = trajectory_arrays(episode_to_batch(episode))
    rows = [decision.obs for decision in episode.steps.decisions]
    expected = collate_batch(observations_to_batch(rows))
    for field in fields(Padded):
        np.testing.assert_array_equal(
            getattr(arrays.inputs, field.name), getattr(expected, field.name)
        )
    np.testing.assert_array_equal(
        arrays.action, [decision.action for decision in episode.steps.decisions]
    )
    assert arrays.behavior_logp is not None
    assert arrays.policy_version == episode.policy_version


def test_a_shard_reads_into_arrays_with_its_stamp_checked() -> None:
    shard = next(shard for shard in shards() if shard.metadata.mode == CLONING_MODE)
    sink = io.BytesIO()
    write_shard(sink, shard.metadata, shard.episodes)
    metadata, episodes = read_shard_arrays(io.BytesIO(sink.getvalue()))
    assert metadata == shard.metadata
    arrays = list(episodes)
    assert len(arrays) == len(shard.episodes)
    assert arrays[0].behavior_logp is None
    assert arrays[0].policy_version is None
    assert bool(arrays[0].terminal[-1]) and not bool(arrays[0].terminal[0])
