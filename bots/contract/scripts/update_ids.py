"""Append new cards and decks from presetDecks.json to the contract id tables.

The tables are append-only. Existing rows never change or move, so the script
checks every table against its lock file before it appends, and it refuses to
run when a row was edited by hand. The server test
`soak::tests_contract_ids` fails when the soak plays a card or deck that has
no id here.

Run from anywhere: `python3 bots/contract/scripts/update_ids.py`.
"""

import csv
import hashlib
import io
import json
import sys
from dataclasses import dataclass
from pathlib import Path

CONTRACT_DIR = Path(__file__).resolve().parent.parent
PRESET_DECKS = CONTRACT_DIR.parent.parent / "frontend" / "src" / "utils" / "presetDecks.json"

RESERVED_CARD_NAMES = ("<pad>", "<unknown>")
LOCK_ROWS_KEY = "rows"
LOCK_SHA_KEY = "sha256"


@dataclass(frozen=True)
class Table:
    csv_path: Path
    lock_path: Path
    header: tuple[str, str]
    reserved: tuple[str, ...]


CARD_TABLE = Table(
    CONTRACT_DIR / "card_ids.csv",
    CONTRACT_DIR / "card_ids.lock",
    ("id", "name"),
    RESERVED_CARD_NAMES,
)
DECK_TABLE = Table(
    CONTRACT_DIR / "deck_ids.csv",
    CONTRACT_DIR / "deck_ids.lock",
    ("id", "slug"),
    (),
)


def render(table: Table, names: list[str]) -> str:
    out = io.StringIO()
    writer = csv.writer(out, lineterminator="\n")
    writer.writerow(table.header)
    for index, name in enumerate(names):
        writer.writerow((index, name))
    return out.getvalue()


def read_lock(table: Table) -> tuple[int, str]:
    fields = dict(line.split(" ", 1) for line in table.lock_path.read_text().splitlines())
    return int(fields[LOCK_ROWS_KEY]), fields[LOCK_SHA_KEY]


def read_names(table: Table) -> list[str]:
    if not table.csv_path.exists():
        return list(table.reserved)
    text = table.csv_path.read_text()
    rows, sha = read_lock(table)
    names = [row[1] for row in list(csv.reader(io.StringIO(text)))[1:]]
    if len(names) != rows or hashlib.sha256(text.encode()).hexdigest() != sha:
        sys.exit(f"{table.csv_path.name} does not match its lock file; rows are append-only")
    return names


def write(table: Table, names: list[str]) -> None:
    text = render(table, names)
    table.csv_path.write_text(text)
    digest = hashlib.sha256(text.encode()).hexdigest()
    table.lock_path.write_text(f"{LOCK_ROWS_KEY} {len(names)}\n{LOCK_SHA_KEY} {digest}\n")


def append(table: Table, wanted: list[str]) -> int:
    names = read_names(table)
    known = set(names)
    added = [name for name in wanted if name not in known]
    write(table, names + added)
    return len(added)


def main() -> None:
    presets = json.loads(PRESET_DECKS.read_text())
    deck_slugs = [deck["id"] for deck in presets]
    card_names = sorted({name for deck in presets for name, _ in deck["main"] + deck["sideboard"]})
    cards = append(CARD_TABLE, card_names)
    decks = append(DECK_TABLE, deck_slugs)
    print(f"appended {cards} cards and {decks} decks")


if __name__ == "__main__":
    main()
