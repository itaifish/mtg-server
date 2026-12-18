"""Shard files: Arrow IPC streams with zstd buffer compression, one record batch per episode."""

from collections.abc import Iterable, Iterator
from io import IOBase
from typing import Final, Literal

import pyarrow as pa
from pyarrow import ipc

from mtg_contract.batch import batch_to_episode, episode_to_batch
from mtg_contract.episode import Episode
from mtg_contract.metadata import ShardMetadata
from mtg_contract.schema import trajectory_schema

COMPRESSION: Final[Literal["zstd"]] = "zstd"


class ModeMismatchError(ValueError):
    def __init__(self, mode: str) -> None:
        super().__init__(f"a {mode} shard cannot hold this episode")


def write_shard(sink: IOBase, metadata: ShardMetadata, episodes: Iterable[Episode]) -> None:
    schema = trajectory_schema().with_metadata(metadata.to_map())
    options = ipc.IpcWriteOptions(compression=COMPRESSION)
    with ipc.new_stream(sink, schema, options=options) as writer:
        for episode in episodes:
            if not metadata.accepts(episode.steps):
                raise ModeMismatchError(metadata.mode)
            writer.write_batch(episode_to_batch(episode).replace_schema_metadata(metadata.to_map()))


class ShardReader:
    """Opens a shard, and rejects one written with another schema or encoder version."""

    def __init__(self, source: IOBase | pa.Buffer) -> None:
        self._reader = ipc.open_stream(source)
        self.metadata = ShardMetadata.from_map(self._reader.schema.metadata or {})

    def __iter__(self) -> Iterator[Episode]:
        for batch in self._reader:
            episode = batch_to_episode(batch)
            if not self.metadata.accepts(episode.steps):
                raise ModeMismatchError(self.metadata.mode)
            yield episode
