"""`card_parts.csv`, the feature vector of every distinct mode and activated ability, checked
against its lock. `parts.rs` defines the table, and `encoder.md`, Card parts, describes it."""

from dataclasses import dataclass
from functools import cache

import numpy as np

from mtg_contract.features import FIELD_SEPARATOR, Features, header, lock_features_version
from mtg_contract.ids import TableMismatchError, TableStamp, prefix_sha256, read_lock
from mtg_contract.spec import CONTRACT_DIR, spec

CARD_PARTS = CONTRACT_DIR / "card_parts.csv"
CARD_PARTS_LOCK = CONTRACT_DIR / "card_parts.lock"
KEY_COLUMN = "key"
RESERVED_KEYS = ("<none>", "<unknown>")
NO_PART, UNKNOWN_PART = range(len(RESERVED_KEYS))


def parts_header() -> str:
    """`id`, `key`, then the feature columns of `card_features.csv`."""
    first, _, columns = header().partition(FIELD_SEPARATOR)
    return FIELD_SEPARATOR.join([first, KEY_COLUMN, columns])


@dataclass(frozen=True)
class PartTable:
    text: str
    keys: tuple[str, ...]
    rows: tuple[tuple[int, ...], ...]

    def prefix_stamp(self, rows: int) -> TableStamp:
        if rows > len(self.rows):
            raise TableMismatchError(
                f"the stamp names {rows} rows of {CARD_PARTS.name}, "
                f"but this build has {len(self.rows)}"
            )
        return TableStamp(rows, prefix_sha256(self.text, rows))

    def stamp(self) -> TableStamp:
        return self.prefix_stamp(len(self.rows))

    def check(self, remote: TableStamp) -> None:
        """Accepts a stamp from a table that is this table or a prefix of it."""
        if self.prefix_stamp(remote.rows) != remote:
            raise TableMismatchError(
                f"the stamp's {CARD_PARTS.name} is not a prefix of this build's"
            )

    def model_input(self) -> Features:
        """The rows as the model reads them: `sign(x) * ln(1 + |x|)` of each raw value."""
        width = spec().constants.F_CARD
        raw = np.asarray(self.rows, dtype=np.float64).reshape(len(self.rows), width)
        return (np.sign(raw) * np.log1p(np.abs(raw))).astype(np.float32)


def parse_part_table(csv_text: str, lock_text: str) -> PartTable:
    lines = csv_text.splitlines()
    if not lines or lines[0] != parts_header():
        raise ValueError(f"the {CARD_PARTS.name} header does not match card_features.csv")
    width = spec().constants.F_CARD
    keys: list[str] = []
    rows: list[tuple[int, ...]] = []
    for position, line in enumerate(lines[1:]):
        fields = line.split(FIELD_SEPARATOR)
        if fields[0] != str(position) or len(fields) != width + 2:
            raise ValueError(
                f"{CARD_PARTS.name} row {position} is not its id, key and F_CARD values"
            )
        keys.append(fields[1])
        rows.append(tuple(int(value) for value in fields[2:]))
    if tuple(keys[: len(RESERVED_KEYS)]) != RESERVED_KEYS:
        raise ValueError(f"{CARD_PARTS.name} does not start with {RESERVED_KEYS}")
    lock_rows, lock_sha = read_lock(lock_text)
    if len(rows) != lock_rows or prefix_sha256(csv_text, len(rows)) != lock_sha:
        raise ValueError(f"{CARD_PARTS.name} does not match its lock file")
    lock_version = lock_features_version(lock_text)
    if lock_version != spec().features_version:
        raise TableMismatchError(
            f"{CARD_PARTS.name} was computed for features_version {lock_version}, "
            f"and this build is features_version {spec().features_version}"
        )
    return PartTable(csv_text, tuple(keys), tuple(rows))


@cache
def part_table() -> PartTable:
    return parse_part_table(CARD_PARTS.read_text(), CARD_PARTS_LOCK.read_text())
