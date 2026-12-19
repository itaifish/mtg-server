"""The `observations` bytes of an `ActRequest`, as `observations.rs` defines them."""

import io
from collections.abc import Sequence

import pyarrow as pa
from pyarrow import ipc

from mtg_contract.batch import batch_to_observations, observations_to_batch
from mtg_contract.schema import observation_schema
from mtg_contract.stamp import Stamp, check_stamp, stamp_metadata
from mtg_contract.tensors import ObsRow


def encode_observations(rows: Sequence[ObsRow]) -> bytes:
    metadata = stamp_metadata(Stamp.local())
    schema = observation_schema().with_metadata(metadata)
    sink = io.BytesIO()
    with ipc.new_stream(sink, schema) as writer:
        writer.write_batch(observations_to_batch(rows).replace_schema_metadata(metadata))
    return sink.getvalue()


def decode_observations(data: bytes) -> list[ObsRow]:
    """Reads one request, and rejects another stamp or other than one record batch."""
    reader = ipc.open_stream(pa.py_buffer(data))
    check_stamp(reader.schema.metadata or {})
    batches = list(reader)
    if len(batches) != 1:
        raise ValueError(f"the observation stream holds {len(batches)} record batches, not 1")
    return batch_to_observations(batches[0])
