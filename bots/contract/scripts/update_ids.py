"""Append new rows to the contract id tables. Existing rows never change or move.

Cards and decks come from presetDecks.json. Tokens and creature types cannot be read from
that file, so the server test `soak::tests_contract_ids` prints the missing ones, and they
are added with `--add`, for example `--add 'token:Eldrazi Spawn' 'creature_type:Eldrazi'`.

The script checks every table against its lock before it appends. It refuses to run when a
table was edited by hand, when a lock exists without its table, or when a table would grow
past its capacity in schema.json.

Run from anywhere: `python3 bots/contract/scripts/update_ids.py [--add NAME ...]`.
"""

import argparse
import csv
import hashlib
import io
import json
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

CONTRACT_DIR = Path(__file__).resolve().parent.parent
PRESET_DECKS = CONTRACT_DIR.parent.parent / "frontend" / "src" / "utils" / "presetDecks.json"
SCHEMA = CONTRACT_DIR / "schema.json"

RESERVED_CARD_NAMES = ("<pad>", "<unknown>")
LOCK_ROWS_KEY = "rows"
LOCK_SHA_KEY = "sha256"
ADDABLE_PREFIXES = ("token:", "creature_type:")
MAIN_SECTION = "main"
SIDEBOARD_SECTION = "sideboard"

type Row = tuple[str, ...]


@dataclass(frozen=True)
class Table:
    csv_path: Path
    lock_path: Path
    header: tuple[str, ...]
    reserved: tuple[Row, ...]
    capacity_key: str


def render(table: Table, rows: list[Row]) -> str:
    out = io.StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(table.header)
    for index, row in enumerate(rows):
        writer.writerow((index, *row))
    return out.getvalue()


def read_lock(table: Table) -> tuple[int, str]:
    fields = dict(line.split(" ", 1) for line in table.lock_path.read_text().splitlines())
    return int(fields[LOCK_ROWS_KEY]), fields[LOCK_SHA_KEY]


def read_rows(table: Table) -> list[Row]:
    if not table.csv_path.exists():
        if table.lock_path.exists():
            sys.exit(
                f"{table.lock_path.name} exists without {table.csv_path.name}; restore the table"
            )
        return list(table.reserved)
    text = table.csv_path.read_text()
    rows, sha = read_lock(table)
    parsed = [tuple(row[1:]) for row in list(csv.reader(io.StringIO(text)))[1:]]
    if len(parsed) != rows or hashlib.sha256(text.encode()).hexdigest() != sha:
        sys.exit(f"{table.csv_path.name} does not match its lock file; rows are append-only")
    return parsed


def write(table: Table, rows: list[Row]) -> None:
    text = render(table, rows)
    table.csv_path.write_text(text)
    digest = hashlib.sha256(text.encode()).hexdigest()
    table.lock_path.write_text(f"{LOCK_ROWS_KEY} {len(rows)}\n{LOCK_SHA_KEY} {digest}\n")


def append(table: Table, wanted: Sequence[Row], capacity: int) -> int:
    rows = read_rows(table)
    known = set(rows)
    added = [row for row in wanted if row not in known]
    if len(rows) + len(added) > capacity:
        sys.exit(f"{table.csv_path.name} would have {len(rows) + len(added)} rows, over {capacity}")
    write(table, rows + added)
    return len(added)


def decklist_sha256(main: list[list[object]], sideboard: list[list[object]]) -> str:
    """The SHA-256 of a decklist, as `decklist_sha256` in `rust/src/ids.rs` computes it."""
    lines = []
    for section, entries in ((MAIN_SECTION, main), (SIDEBOARD_SECTION, sideboard)):
        for name, count in sorted((str(name), int(str(count))) for name, count in entries):
            lines.append(f"{section}\t{count}\t{name}\n")
    return hashlib.sha256("".join(lines).encode()).hexdigest()


CARD_TABLE = Table(
    CONTRACT_DIR / "card_ids.csv",
    CONTRACT_DIR / "card_ids.lock",
    ("id", "name"),
    tuple((name,) for name in RESERVED_CARD_NAMES),
    "CARD_CAPACITY",
)
DECK_TABLE = Table(
    CONTRACT_DIR / "deck_ids.csv",
    CONTRACT_DIR / "deck_ids.lock",
    ("id", "slug", "list_sha256"),
    (),
    "POSTERIOR_OTHER_SLOT",
)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--add", nargs="*", default=[], help="token: or creature_type: rows")
    names: list[str] = parser.parse_args().add
    bad = [name for name in names if not name.startswith(ADDABLE_PREFIXES)]
    if bad:
        sys.exit(f"--add takes token: and creature_type: rows only, not {bad}")
    constants = json.loads(SCHEMA.read_text())["constants"]
    presets = json.loads(PRESET_DECKS.read_text())
    decks: list[Row] = [
        (str(deck["id"]), decklist_sha256(deck["main"], deck["sideboard"])) for deck in presets
    ]
    cards = sorted({name for deck in presets for name, _ in deck["main"] + deck["sideboard"]})
    card_rows: list[Row] = [(str(name),) for name in [*cards, *names]]
    added_cards = append(CARD_TABLE, card_rows, constants[CARD_TABLE.capacity_key])
    added_decks = append(DECK_TABLE, decks, constants[DECK_TABLE.capacity_key])
    print(f"appended {added_cards} card rows and {added_decks} deck rows")


if __name__ == "__main__":
    main()
