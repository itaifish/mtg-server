from __future__ import annotations

import struct

import pyarrow as pa
import pytest
from golden import assert_fixture, read_fixture
from pyarrow import ipc

from mtg_contract.names import ColumnName
from mtg_contract.schema import (
    observation_schema,
    parity_schema,
    schema_message,
    trajectory_schema,
)
from mtg_contract.spec import spec

IPC_CONTINUATION = b"\xff\xff\xff\xff"
LENGTH_FORMAT = "<i"
OBSERVATION_ALLOWLIST = (
    ColumnName.TOKENS_CAT,
    ColumnName.TOKENS_NUM,
    ColumnName.CAND_KIND,
    ColumnName.CAND_CARD,
    ColumnName.CAND_PART,
    ColumnName.CAND_REF,
    ColumnName.CAND_NUM,
)
ONNX_ALLOWLIST = (
    "tokens_cat",
    "tokens_num",
    "token_mask",
    "cand_kind",
    "cand_card",
    "cand_part",
    "cand_ref",
    "cand_num",
    "cand_mask",
)
PRIVILEGED = (
    ColumnName.LIST_SHA256,
    ColumnName.OPPONENT_LIST_SHA256,
    ColumnName.PRESET_DECK_ID,
    ColumnName.OPPONENT_PRESET_DECK_ID,
    ColumnName.GAME_SEED,
    ColumnName.POLICY_SEED,
    ColumnName.OPPONENT,
    ColumnName.CHECKPOINT_ID,
    ColumnName.POLICY_VERSION,
)
LABEL_WORDS = ("deck", "list", "preset", "family")


def test_the_trajectory_schema_lists_every_column_in_order() -> None:
    assert trajectory_schema().names == [column.name for column in spec().columns]
    assert trajectory_schema().field(ColumnName.CHECKPOINT_ID.value).type == pa.utf8()


def test_the_observation_and_parity_schemas_extend_the_listed_columns() -> None:
    assert observation_schema().names == list(spec().observation_columns)
    extra = [column.name for column in spec().parity.extra_columns]
    assert parity_schema().names == [*spec().observation_columns, *extra]


def test_the_model_inputs_are_exactly_the_allowlists() -> None:
    assert spec().observation_columns == tuple(name.value for name in OBSERVATION_ALLOWLIST)
    assert tuple(tensor.name for tensor in spec().onnx_inputs) == ONNX_ALLOWLIST
    for name in (*spec().observation_columns, *ONNX_ALLOWLIST):
        assert all(word not in name for word in LABEL_WORDS), name


def test_the_privileged_columns_are_not_observations() -> None:
    assert spec().privileged_columns == tuple(name.value for name in PRIVILEGED)
    for name in PRIVILEGED:
        assert name.value not in spec().observation_columns
        assert spec().column(name.value).name == name.value


def _decode(message: bytes) -> pa.Schema:
    framed = IPC_CONTINUATION + struct.pack(LENGTH_FORMAT, len(message)) + message
    return ipc.read_schema(pa.py_buffer(framed))


@pytest.mark.parametrize(
    ("name", "schema"),
    [
        ("trajectory_schema", trajectory_schema()),
        ("observation_schema", observation_schema()),
        ("parity_schema", parity_schema()),
    ],
)
def test_the_schema_matches_rust(name: str, schema: pa.Schema) -> None:
    """Pins this package's message, then checks the Rust message re-encodes to the same bytes."""
    ours = schema_message(schema)
    assert_fixture(f"{name}.python.bin", ours)
    decoded = _decode(read_fixture(f"{name}.rust.bin"))
    assert decoded.equals(schema)
    assert schema_message(decoded) == ours


def test_every_onnx_input_states_its_pad_value() -> None:
    assert all(tensor.pad is not None for tensor in spec().onnx_inputs)
    assert [tensor.name for tensor in spec().onnx_outputs] == ["logits", "value"]
