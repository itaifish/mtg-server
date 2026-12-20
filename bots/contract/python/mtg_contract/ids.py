"""The append-only card and deck id tables, checked against their lock files. Deck ids are
evaluation labels, and no model input reads them."""

import csv
import hashlib
import io
from dataclasses import dataclass
from functools import cache

from mtg_contract.spec import CONTRACT_DIR, spec

CARD_IDS = CONTRACT_DIR / "card_ids.csv"
CARD_LOCK = CONTRACT_DIR / "card_ids.lock"
DECK_IDS = CONTRACT_DIR / "deck_ids.csv"
DECK_LOCK = CONTRACT_DIR / "deck_ids.lock"

PAD_CARD = 0
UNKNOWN_CARD = 1
RESERVED_CARD_NAMES = ("<pad>", "<unknown>")
TOKEN_PREFIX = "token:"
CREATURE_TYPE_PREFIX = "creature_type:"
LOCK_ROWS_KEY = "rows"
LOCK_SHA_KEY = "sha256"
LINE_END = "\n"
DECK_KEY_COLUMNS = 2
MAIN_SECTION = "main"
SIDEBOARD_SECTION = "sideboard"


class LockMismatchError(ValueError):
    pass


class TableMismatchError(ValueError):
    pass


@dataclass(frozen=True)
class TableStamp:
    rows: int
    sha256: str


def prefix_sha256(text: str, rows: int) -> str:
    """The SHA-256 of a table's header line and its first `rows` rows, byte for byte."""
    lines = text.splitlines(keepends=True)[: rows + 1]
    return hashlib.sha256("".join(lines).encode()).hexdigest()


def read_lock(lock_text: str) -> tuple[int, str]:
    lock = dict(line.split(" ", 1) for line in lock_text.splitlines())
    return int(lock[LOCK_ROWS_KEY]), lock[LOCK_SHA_KEY]


@dataclass(frozen=True)
class IdTable:
    file: str
    text: str
    keys: tuple[tuple[str, ...], ...]

    def id(self, *key: str) -> int:
        return self.keys.index(key)

    def prefix_stamp(self, rows: int) -> TableStamp:
        """The SHA-256 of the header line and the first `rows` rows, byte for byte."""
        if rows > len(self.keys):
            raise TableMismatchError(
                f"the stamp names {rows} rows of {self.file}, but this build has {len(self.keys)}"
            )
        return TableStamp(rows, prefix_sha256(self.text, rows))

    def stamp(self) -> TableStamp:
        return self.prefix_stamp(len(self.keys))

    def check(self, remote: TableStamp) -> None:
        """Accepts a stamp from a table that is this table or a prefix of it."""
        if self.prefix_stamp(remote.rows) != remote:
            raise TableMismatchError(f"the stamp's {self.file} is not a prefix of this build's")


def parse_table(file: str, csv_text: str, lock_text: str) -> IdTable:
    lock_rows, lock_sha = read_lock(lock_text)
    rows = list(csv.reader(io.StringIO(csv_text)))[1:]
    for position, row in enumerate(rows):
        if int(row[0]) != position:
            raise ValueError(
                f"{file} row {position} has id {row[0]}; ids must equal their row number"
            )
    digest = hashlib.sha256(csv_text.encode()).hexdigest()
    if len(rows) != lock_rows or digest != lock_sha:
        raise LockMismatchError(
            f"{file} does not match its lock file; rows are append-only, "
            "so run bots/contract/scripts/update_ids.py"
        )
    return IdTable(file, csv_text, tuple(tuple(row[1:]) for row in rows))


def parse_card_table(csv_text: str, lock_text: str) -> IdTable:
    table = parse_table(CARD_IDS.name, csv_text, lock_text)
    for id_, name in zip((PAD_CARD, UNKNOWN_CARD), RESERVED_CARD_NAMES, strict=True):
        if table.keys[id_] != (name,):
            raise ValueError(f"{CARD_IDS.name} row {id_} must be {name!r}")
    if len(table.keys) > spec().constants.CARD_CAPACITY:
        raise ValueError(f"{CARD_IDS.name} is over CARD_CAPACITY")
    return table


def parse_deck_table(csv_text: str, lock_text: str) -> IdTable:
    table = parse_table(DECK_IDS.name, csv_text, lock_text)
    if any(len(key) != DECK_KEY_COLUMNS for key in table.keys):
        raise ValueError(f"{DECK_IDS.name} rows need id, slug and list_sha256")
    if len(table.keys) > spec().constants.DECK_TABLE_CAPACITY:
        raise ValueError(f"{DECK_IDS.name} is over DECK_TABLE_CAPACITY")
    return table


def decklist_sha256(main: list[tuple[str, int]], sideboard: list[tuple[str, int]]) -> str:
    """As `decklist_sha256` in `rust/src/ids.rs`."""
    lines = [
        f"{section}\t{count}\t{name}{LINE_END}"
        for section, entries in ((MAIN_SECTION, main), (SIDEBOARD_SECTION, sideboard))
        for name, count in sorted(entries)
    ]
    return hashlib.sha256("".join(lines).encode()).hexdigest()


def latest_deck(table: IdTable, slug: str) -> int:
    """The newest id of a slug, for code that names a deck without its list."""
    ids = [position for position, key in enumerate(table.keys) if key[0] == slug]
    if not ids:
        raise KeyError(f"{DECK_IDS.name} has no deck {slug!r}")
    return ids[-1]


@cache
def card_table() -> IdTable:
    return parse_card_table(CARD_IDS.read_text(), CARD_LOCK.read_text())


@cache
def deck_table() -> IdTable:
    return parse_deck_table(DECK_IDS.read_text(), DECK_LOCK.read_text())
