"""The card feature and card part tables a network trains with, kept in every checkpoint's state
so a resumed or exported network never depends on the build's `card_features.csv` or
`card_parts.csv`.

A checkpoint trained under another `features_version` holds rows and a column count this build
cannot name. Its state carries the raw CSV text of those rows and their stamp, and the text is
checked against the stamp's SHA-256 when it is read back.
"""

from __future__ import annotations

import dataclasses
from dataclasses import dataclass
from typing import Any

import numpy as np
import torch
from mtg_contract.features import FIELD_SEPARATOR, feature_table
from mtg_contract.ids import TableStamp, prefix_sha256
from mtg_contract.parts import part_table
from mtg_contract.stamp import Stamp
from torch import Tensor

CSV_KEY, ROWS_KEY, SHA_KEY = "csv", "rows", "sha256"
TABLE_KEYS = (CSV_KEY, ROWS_KEY, SHA_KEY)
VERSION_KEY, CARDS_KEY, PARTS_KEY = "features_version", "cards", "parts"
HEADER_LINES = 1
# `card_features.csv` rows start with the id, and `card_parts.csv` rows with the id and the key.
CARD_LEADING_COLUMNS = 1
PART_LEADING_COLUMNS = 2


class TrainedFeaturesError(ValueError):
    """A saved table does not match its stamp."""


@dataclass(frozen=True)
class SavedTable:
    """`text` is the header line and the first `table.rows` rows of a CSV table, byte for byte.
    Each row holds `leading` id and key columns before its feature values."""

    text: str
    table: TableStamp
    leading: int

    @classmethod
    def prefix(cls, text: str, rows: int, leading: int) -> SavedTable:
        lines = text.splitlines(keepends=True)[: rows + HEADER_LINES]
        joined = "".join(lines)
        return cls(joined, TableStamp(rows, prefix_sha256(joined, rows)), leading)

    def raw(self) -> np.ndarray[Any, np.dtype[np.int64]]:
        """The integer rows in id order, one column per feature."""
        lines = self.text.splitlines()[HEADER_LINES:]
        values = [
            [int(value) for value in line.split(FIELD_SEPARATOR)[self.leading :]] for line in lines
        ]
        return np.asarray(values, dtype=np.int64).reshape(len(lines), -1)

    def model_input(self) -> Tensor:
        """The rows as the model reads them: `sign(x) * ln(1 + |x|)` of each raw value."""
        raw = self.raw().astype(np.float64)
        return torch.from_numpy((np.sign(raw) * np.log1p(np.abs(raw))).astype(np.float32))

    def to_state(self) -> dict[str, Any]:
        return {CSV_KEY: self.text, ROWS_KEY: self.table.rows, SHA_KEY: self.table.sha256}

    @classmethod
    def from_state(cls, state: dict[str, Any], leading: int) -> SavedTable:
        missing = [key for key in TABLE_KEYS if key not in state]
        if missing:
            raise TrainedFeaturesError(f"a saved table has no {', '.join(missing)}")
        saved = cls(
            str(state[CSV_KEY]), TableStamp(int(state[ROWS_KEY]), str(state[SHA_KEY])), leading
        )
        rows = len(saved.text.splitlines()) - HEADER_LINES
        if rows != saved.table.rows:
            raise TrainedFeaturesError(
                f"a saved table has {rows} rows and its stamp names {saved.table.rows}"
            )
        if prefix_sha256(saved.text, rows) != saved.table.sha256:
            raise TrainedFeaturesError("a saved table does not hash to its stamp")
        return saved


@dataclass(frozen=True)
class TrainedFeatures:
    """The card feature rows and the card part rows of one network, both computed for
    `features_version`."""

    features_version: int
    cards: SavedTable
    parts: SavedTable

    @classmethod
    def local(cls, rows: int | None = None) -> TrainedFeatures:
        """This build's tables, with the first `rows` card rows."""
        cards, parts = feature_table(), part_table()
        count = len(cards.rows) if rows is None else rows
        return cls(
            Stamp.local().features_version,
            SavedTable.prefix(cards.text, count, CARD_LEADING_COLUMNS),
            SavedTable.prefix(parts.text, len(parts.rows), PART_LEADING_COLUMNS),
        )

    @property
    def table(self) -> TableStamp:
        """The stamp of the card feature rows."""
        return self.cards.table

    def model_input(self) -> Tensor:
        return self.cards.model_input()

    def stamp(self) -> Stamp:
        """The stamp a network trained with these rows is exported with."""
        return dataclasses.replace(
            Stamp.local(),
            features_version=self.features_version,
            card_features=self.cards.table,
            card_parts=self.parts.table,
        )

    def to_state(self) -> dict[str, Any]:
        return {
            VERSION_KEY: self.features_version,
            CARDS_KEY: self.cards.to_state(),
            PARTS_KEY: self.parts.to_state(),
        }

    @classmethod
    def from_state(cls, state: dict[str, Any]) -> TrainedFeatures:
        """Reads saved tables and checks the rows and SHA-256 of each against its stamp."""
        missing = [key for key in (VERSION_KEY, CARDS_KEY, PARTS_KEY) if key not in state]
        if missing:
            raise TrainedFeaturesError(f"the saved feature tables have no {', '.join(missing)}")
        return cls(
            int(state[VERSION_KEY]),
            SavedTable.from_state(state[CARDS_KEY], CARD_LEADING_COLUMNS),
            SavedTable.from_state(state[PARTS_KEY], PART_LEADING_COLUMNS),
        )
