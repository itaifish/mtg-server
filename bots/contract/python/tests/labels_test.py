from dataclasses import fields, replace

import numpy as np
from golden import shards

from mtg_contract.batch import episode_to_batch
from mtg_contract.columnar import collate_batch
from mtg_contract.episode import Episode
from mtg_contract.labels import PrivilegedLabels
from mtg_contract.spec import spec

POISON_BYTE = 0xAB
POISON_PRESET = 65535


def _poisoned(labels: PrivilegedLabels) -> list[PrivilegedLabels]:
    poison = bytes([POISON_BYTE]) * spec().constants.LIST_SHA256_BYTES
    return [
        replace(labels, list_sha256=poison),
        replace(labels, opponent_list_sha256=poison),
        replace(labels, preset=POISON_PRESET),
        replace(labels, opponent_preset=None),
    ]


def test_poisoning_a_privileged_label_leaves_the_model_inputs_identical() -> None:
    original = shards()[0].episodes[0]
    batch = episode_to_batch(original)
    inputs = collate_batch(batch)
    for labels in _poisoned(original.game.labels):
        changed = Episode(replace(original.game, labels=labels), original.steps, original.end)
        changed_batch = episode_to_batch(changed)
        changed_inputs = collate_batch(changed_batch)
        for field in fields(inputs):
            np.testing.assert_array_equal(
                getattr(changed_inputs, field.name), getattr(inputs, field.name)
            )
        for name in batch.schema.names:
            if name not in spec().privileged_columns:
                assert changed_batch.column(name).equals(batch.column(name)), name
        assert not changed_batch.equals(batch)
