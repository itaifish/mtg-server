import json

import pytest

from mtg_contract.ids import (
    CARD_IDS,
    CARD_LOCK,
    PAD_CARD,
    RESERVED_CARD_NAMES,
    TOKEN_PREFIX,
    UNKNOWN_CARD,
    LockMismatchError,
    TableMismatchError,
    TableStamp,
    card_table,
    deck_table,
    decklist_sha256,
    parse_card_table,
)
from mtg_contract.spec import CONTRACT_DIR

CARD_CSV = CARD_IDS.read_text()
CARD_LOCK_TEXT = CARD_LOCK.read_text()
PRESET_DECKS = CONTRACT_DIR.parent.parent / "frontend" / "src" / "utils" / "presetDecks.json"
RENAMED_ROW = 5


def _lines() -> list[str]:
    return CARD_CSV.splitlines(keepends=True)


def test_the_committed_tables_match_their_locks() -> None:
    assert card_table().keys[PAD_CARD] == (RESERVED_CARD_NAMES[0],)
    assert card_table().keys[UNKNOWN_CARD] == (RESERVED_CARD_NAMES[1],)
    assert card_table().id(f"{TOKEN_PREFIX}Eldrazi Spawn") > UNKNOWN_CARD


def test_every_preset_decklist_hash_has_a_row() -> None:
    for deck in json.loads(PRESET_DECKS.read_text()):
        main = [(name, count) for name, count in deck["main"]]
        sideboard = [(name, count) for name, count in deck["sideboard"]]
        assert deck_table().id(deck["id"], decklist_sha256(main, sideboard)) >= 0


def test_a_changed_row_fails() -> None:
    lines = _lines()
    lines[RENAMED_ROW] = lines[RENAMED_ROW].rstrip("\n") + " Renamed\n"
    with pytest.raises(LockMismatchError):
        parse_card_table("".join(lines), CARD_LOCK_TEXT)


def test_a_moved_row_fails() -> None:
    lines = _lines()
    third_id, third_name = lines[3].split(",", 1)
    fourth_id, fourth_name = lines[4].split(",", 1)
    lines[3], lines[4] = f"{third_id},{fourth_name}", f"{fourth_id},{third_name}"
    with pytest.raises(LockMismatchError):
        parse_card_table("".join(lines), CARD_LOCK_TEXT)


def test_an_appended_row_without_the_lock_fails() -> None:
    with pytest.raises(LockMismatchError):
        parse_card_table(CARD_CSV + f"{len(_lines()) - 1},New Card\n", CARD_LOCK_TEXT)


def test_an_id_out_of_order_fails() -> None:
    lines = _lines()
    lines[2] = "99" + lines[2][lines[2].index(",") :]
    with pytest.raises(ValueError, match="ids must equal their row number"):
        parse_card_table("".join(lines), CARD_LOCK_TEXT)


def test_a_table_accepts_stamps_of_its_prefixes_only() -> None:
    table = card_table()
    full = table.stamp()
    prefix = table.prefix_stamp(full.rows - 1)
    table.check(full)
    table.check(prefix)
    with pytest.raises(TableMismatchError):
        table.check(TableStamp(prefix.rows, full.sha256))
    with pytest.raises(TableMismatchError):
        table.check(TableStamp(full.rows + 1, full.sha256))
