"""The facts every episode of one shard shares, stored as the shard's schema metadata."""

from dataclasses import dataclass

from mtg_contract.episode import ClonedSteps, Steps
from mtg_contract.names import MetadataKey
from mtg_contract.spec import spec
from mtg_contract.version import ENCODER_VERSION

MODE_VOCABULARY = "mode"
CLONING_MODE = "bc"


class VersionMismatchError(ValueError):
    pass


@dataclass(frozen=True)
class ShardMetadata:
    engine_commit: str
    macro_version: int
    run_id: str
    actor_id: str
    mode: str

    def __post_init__(self) -> None:
        if self.mode not in spec().vocabularies[MODE_VOCABULARY]:
            raise ValueError(f"mode has no value named {self.mode!r}")

    def to_map(self) -> dict[bytes, bytes]:
        """The schema metadata, with this package's schema and encoder versions."""
        values = {
            MetadataKey.SCHEMA_VERSION: str(spec().schema_version),
            MetadataKey.ENCODER_VERSION: ENCODER_VERSION,
            MetadataKey.ENGINE_COMMIT: self.engine_commit,
            MetadataKey.MACRO_VERSION: str(self.macro_version),
            MetadataKey.RUN_ID: self.run_id,
            MetadataKey.ACTOR_ID: self.actor_id,
            MetadataKey.MODE: self.mode,
        }
        return {key.encode(): value.encode() for key, value in values.items()}

    @classmethod
    def from_map(cls, raw: dict[bytes, bytes]) -> "ShardMetadata":
        """Reads schema metadata, and rejects a shard with another schema or encoder version."""
        values = {key.decode(): value.decode() for key, value in raw.items()}
        missing = [key for key in MetadataKey if key not in values]
        if missing:
            raise ValueError(f"shard metadata has no {missing[0].value!r}")
        expected = {
            MetadataKey.SCHEMA_VERSION: str(spec().schema_version),
            MetadataKey.ENCODER_VERSION: ENCODER_VERSION,
        }
        for key, value in expected.items():
            if values[key] != value:
                raise VersionMismatchError(
                    f"shard metadata {key.value!r} is {values[key]!r}, expected {value!r}"
                )
        return cls(
            engine_commit=values[MetadataKey.ENGINE_COMMIT],
            macro_version=int(values[MetadataKey.MACRO_VERSION]),
            run_id=values[MetadataKey.RUN_ID],
            actor_id=values[MetadataKey.ACTOR_ID],
            mode=values[MetadataKey.MODE],
        )

    def accepts(self, steps: Steps) -> bool:
        """Cloning shards hold purposeful-bot episodes only.

        The other modes hold checkpoint episodes only.
        """
        return isinstance(steps, ClonedSteps) == (self.mode == CLONING_MODE)
