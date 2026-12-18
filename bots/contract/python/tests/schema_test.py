import hashlib
import struct

import pyarrow as pa
import pytest
from golden import FIXTURES, assert_fixture
from pyarrow import ipc

from mtg_contract.schema import observation_schema, schema_message, trajectory_schema
from mtg_contract.spec import ENCODER_PATH, SCHEMA_PATH, spec
from mtg_contract.version import ENCODER_VERSION

IPC_CONTINUATION = b"\xff\xff\xff\xff"
LENGTH_FORMAT = "<i"


def test_the_encoder_version_hashes_both_spec_files() -> None:
    inner = (
        hashlib.sha256(ENCODER_PATH.read_bytes()).digest()
        + hashlib.sha256(SCHEMA_PATH.read_bytes()).digest()
    )
    assert hashlib.sha256(inner).hexdigest() == ENCODER_VERSION


def test_the_trajectory_schema_lists_every_column_in_order() -> None:
    assert trajectory_schema().names == [column.name for column in spec().columns]


def test_the_observation_schema_is_the_listed_subset() -> None:
    assert observation_schema().names == list(spec().observation_columns)


def _decode(message: bytes) -> pa.Schema:
    framed = IPC_CONTINUATION + struct.pack(LENGTH_FORMAT, len(message)) + message
    return ipc.read_schema(pa.py_buffer(framed))


@pytest.mark.parametrize(
    ("name", "schema"),
    [("trajectory_schema", trajectory_schema()), ("observation_schema", observation_schema())],
)
def test_the_schema_matches_rust(name: str, schema: pa.Schema) -> None:
    """Pins this package's message, then checks the Rust message re-encodes to the same bytes."""
    ours = schema_message(schema)
    assert_fixture(f"{name}.python.bin", ours)
    decoded = _decode((FIXTURES / f"{name}.rust.bin").read_bytes())
    assert decoded.equals(schema)
    assert schema_message(decoded) == ours
