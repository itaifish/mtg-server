"""`card_features.csv`, the structural feature vector of every card table row, checked
against its lock and the layout in `schema.json`. `features.rs` computes the rows, and
`encoder.md`, Card features, describes them."""

from dataclasses import dataclass
from functools import cache

import numpy as np
from numpy.typing import NDArray

from mtg_contract.ids import TableMismatchError, TableStamp, prefix_sha256, read_lock
from mtg_contract.spec import CONTRACT_DIR, spec

CARD_FEATURES = CONTRACT_DIR / "card_features.csv"
CARD_FEATURES_LOCK = CONTRACT_DIR / "card_features.lock"
ID_COLUMN = "id"
FIELD_SEPARATOR = ","
RESERVED_FIXED_PREFIX = "reserved_fixed_"
PATH_PREFIX = "path_"
AMOUNT_PREFIX = "amount_"
LOCK_FEATURES_VERSION_KEY = "features_version"

type Features = NDArray[np.float32]


def header() -> str:
    layout = spec().card_features
    names = [
        *layout.fixed,
        *(f"{RESERVED_FIXED_PREFIX}{i}" for i in range(layout.reserved_fixed)),
        *(f"{PATH_PREFIX}{i}" for i in range(layout.path_buckets)),
        *(f"{AMOUNT_PREFIX}{i}" for i in range(layout.amount_buckets)),
    ]
    return FIELD_SEPARATOR.join([ID_COLUMN, *names])


@dataclass(frozen=True)
class FeatureTable:
    text: str
    rows: tuple[tuple[int, ...], ...]

    def prefix_stamp(self, rows: int) -> TableStamp:
        if rows > len(self.rows):
            raise TableMismatchError(
                f"the stamp names {rows} rows of {CARD_FEATURES.name}, "
                f"but this build has {len(self.rows)}"
            )
        return TableStamp(rows, prefix_sha256(self.text, rows))

    def stamp(self) -> TableStamp:
        return self.prefix_stamp(len(self.rows))

    def check(self, remote: TableStamp) -> None:
        """Accepts a stamp from a table that is this table or a prefix of it."""
        if self.prefix_stamp(remote.rows) != remote:
            raise TableMismatchError(
                f"the stamp's {CARD_FEATURES.name} is not a prefix of this build's"
            )

    def model_input(self) -> Features:
        """The rows as the model reads them: `sign(x) * ln(1 + |x|)` of each raw value."""
        width = spec().constants.F_CARD
        raw = np.asarray(self.rows, dtype=np.float64).reshape(len(self.rows), width)
        return (np.sign(raw) * np.log1p(np.abs(raw))).astype(np.float32)


def lock_features_version(lock_text: str) -> int:
    """The `features_version` line of `card_features.lock`."""
    for line in lock_text.splitlines():
        key, _, value = line.partition(" ")
        if key == LOCK_FEATURES_VERSION_KEY:
            return int(value)
    raise ValueError(f"{CARD_FEATURES_LOCK.name} has no {LOCK_FEATURES_VERSION_KEY} line")


def parse_feature_table(csv_text: str, lock_text: str) -> FeatureTable:
    lines = csv_text.splitlines()
    if not lines or lines[0] != header():
        raise ValueError(f"the {CARD_FEATURES.name} header does not match schema.json")
    width = spec().constants.F_CARD
    rows = []
    for position, line in enumerate(lines[1:]):
        fields = line.split(FIELD_SEPARATOR)
        if fields[0] != str(position) or len(fields) != width + 1:
            raise ValueError(f"{CARD_FEATURES.name} row {position} is not its id and F_CARD values")
        rows.append(tuple(int(value) for value in fields[1:]))
    lock_rows, lock_sha = read_lock(lock_text)
    if len(rows) != lock_rows or prefix_sha256(csv_text, len(rows)) != lock_sha:
        raise ValueError(f"{CARD_FEATURES.name} does not match its lock file")
    lock_version = lock_features_version(lock_text)
    if lock_version != spec().features_version:
        raise TableMismatchError(
            f"{CARD_FEATURES.name} was computed for features_version {lock_version}, "
            f"and this build is features_version {spec().features_version}"
        )
    return FeatureTable(csv_text, tuple(rows))


@cache
def feature_table() -> FeatureTable:
    return parse_feature_table(CARD_FEATURES.read_text(), CARD_FEATURES_LOCK.read_text())
