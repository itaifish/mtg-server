"""The append-only card and deck id tables, checked against their lock files."""

import csv
import hashlib
import io
from dataclasses import dataclass
from functools import cache
from pathlib import Path

from mtg_contract.spec import CONTRACT_DIR, spec

CARD_IDS = CONTRACT_DIR / "card_ids.csv"
CARD_LOCK = CONTRACT_DIR / "card_ids.lock"
DECK_IDS = CONTRACT_DIR / "deck_ids.csv"
DECK_LOCK = CONTRACT_DIR / "deck_ids.lock"

PAD_CARD = 0
UNKNOWN_CARD = 1
RESERVED_CARD_NAMES = ("<pad>", "<unknown>")
LOCK_ROWS_KEY = "rows"
LOCK_SHA_KEY = "sha256"


class LockMismatchError(ValueError):
    pass


@dataclass(frozen=True)
class IdTable:
    file: str
    names: tuple[str, ...]

    def id(self, name: str) -> int:
        return self.names.index(name)

    def name(self, id_: int) -> str:
        return self.names[id_]


def parse_table(file: str, csv_text: str, lock_text: str) -> IdTable:
    lock = dict(line.split(" ", 1) for line in lock_text.splitlines())
    rows = list(csv.reader(io.StringIO(csv_text)))[1:]
    for position, (id_, _) in enumerate(rows):
        if int(id_) != position:
            raise ValueError(f"{file} row {position} has id {id_}; ids must equal their row number")
    digest = hashlib.sha256(csv_text.encode()).hexdigest()
    if len(rows) != int(lock[LOCK_ROWS_KEY]) or digest != lock[LOCK_SHA_KEY]:
        raise LockMismatchError(
            f"{file} does not match its lock file; rows are append-only, "
            "so run bots/contract/scripts/update_ids.py"
        )
    return IdTable(file, tuple(name for _, name in rows))


def parse_card_table(csv_text: str, lock_text: str) -> IdTable:
    table = parse_table(CARD_IDS.name, csv_text, lock_text)
    for id_, name in zip((PAD_CARD, UNKNOWN_CARD), RESERVED_CARD_NAMES, strict=True):
        if table.names[id_] != name:
            raise ValueError(f"{CARD_IDS.name} row {id_} must be {name!r}")
    return table


def parse_deck_table(csv_text: str, lock_text: str) -> IdTable:
    table = parse_table(DECK_IDS.name, csv_text, lock_text)
    if len(table.names) > spec().constants.MAX_DECKS:
        raise ValueError(f"{DECK_IDS.name} has more decks than the posterior has slots for")
    return table


def _read(path: Path) -> str:
    return path.read_text()


@cache
def card_table() -> IdTable:
    return parse_card_table(_read(CARD_IDS), _read(CARD_LOCK))


@cache
def deck_table() -> IdTable:
    return parse_deck_table(_read(DECK_IDS), _read(DECK_LOCK))
