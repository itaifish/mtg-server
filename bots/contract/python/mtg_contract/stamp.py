"""The compatibility stamp, as `stamp.rs` defines it: the schema, encoder and features versions,
the card table, the card feature table and the card part table. Shards and request streams carry
it as Arrow schema metadata and ONNX checkpoints as `metadata_props`."""

from collections.abc import Callable
from dataclasses import dataclass

from mtg_contract.features import FeatureTable, feature_table
from mtg_contract.ids import IdTable, TableStamp, card_table
from mtg_contract.names import StampKey
from mtg_contract.parts import PartTable, part_table
from mtg_contract.version import ENCODER_VERSION, FEATURES_VERSION, SCHEMA_VERSION


class VersionMismatchError(ValueError):
    pass


@dataclass(frozen=True)
class Stamp:
    schema_version: int
    encoder_version: int
    features_version: int
    card_table: TableStamp
    card_features: TableStamp
    card_parts: TableStamp

    @classmethod
    def local(cls) -> "Stamp":
        return cls(
            SCHEMA_VERSION,
            ENCODER_VERSION,
            FEATURES_VERSION,
            card_table().stamp(),
            feature_table().stamp(),
            part_table().stamp(),
        )

    def pairs(self) -> dict[str, str]:
        return {
            StampKey.SCHEMA_VERSION: str(self.schema_version),
            StampKey.ENCODER_VERSION: str(self.encoder_version),
            StampKey.FEATURES_VERSION: str(self.features_version),
            StampKey.CARD_TABLE_ROWS: str(self.card_table.rows),
            StampKey.CARD_TABLE_SHA256: self.card_table.sha256,
            StampKey.CARD_FEATURES_ROWS: str(self.card_features.rows),
            StampKey.CARD_FEATURES_SHA256: self.card_features.sha256,
            StampKey.CARD_PARTS_ROWS: str(self.card_parts.rows),
            StampKey.CARD_PARTS_SHA256: self.card_parts.sha256,
        }

    @classmethod
    def read(cls, get: Callable[[str], str | None]) -> "Stamp":
        def text(key: StampKey) -> str:
            value = get(key)
            if value is None:
                raise ValueError(f"the metadata has no {key.value!r}")
            return value

        return cls(
            int(text(StampKey.SCHEMA_VERSION)),
            int(text(StampKey.ENCODER_VERSION)),
            int(text(StampKey.FEATURES_VERSION)),
            TableStamp(int(text(StampKey.CARD_TABLE_ROWS)), text(StampKey.CARD_TABLE_SHA256)),
            TableStamp(int(text(StampKey.CARD_FEATURES_ROWS)), text(StampKey.CARD_FEATURES_SHA256)),
            TableStamp(int(text(StampKey.CARD_PARTS_ROWS)), text(StampKey.CARD_PARTS_SHA256)),
        )

    def check(self, cards: IdTable, features: FeatureTable, parts: PartTable) -> None:
        """Accepts this package's versions and tables that are the local tables or prefixes.

        The feature and part tables are checked only under this package's `features_version`: a
        checkpoint holds the rows it trained with, so rows from another features version are the
        checkpoint's to keep.
        """
        for key, expected, found in (
            (StampKey.SCHEMA_VERSION, SCHEMA_VERSION, self.schema_version),
            (StampKey.ENCODER_VERSION, ENCODER_VERSION, self.encoder_version),
        ):
            if expected != found:
                raise VersionMismatchError(
                    f"the metadata {key.value!r} is {found}, expected {expected}"
                )
        cards.check(self.card_table)
        if self.features_version == FEATURES_VERSION:
            features.check(self.card_features)
            parts.check(self.card_parts)


def stamp_metadata(stamp: Stamp) -> dict[bytes, bytes]:
    return {key.encode(): value.encode() for key, value in stamp.pairs().items()}


def check_stamp(raw: dict[bytes, bytes]) -> Stamp:
    """Reads the stamp from Arrow metadata and checks it against the local tables."""
    values = {key.decode(): value.decode() for key, value in raw.items()}
    stamp = Stamp.read(values.get)
    stamp.check(card_table(), feature_table(), part_table())
    return stamp
