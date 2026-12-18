import pytest

from mtg_contract.ids import (
    CARD_IDS,
    CARD_LOCK,
    DECK_IDS,
    DECK_LOCK,
    PAD_CARD,
    RESERVED_CARD_NAMES,
    UNKNOWN_CARD,
    LockMismatchError,
    card_table,
    deck_table,
    parse_card_table,
    parse_deck_table,
)

CARD_CSV = CARD_IDS.read_text()
CARD_LOCK_TEXT = CARD_LOCK.read_text()


def _lines() -> list[str]:
    return CARD_CSV.splitlines(keepends=True)


def test_the_committed_tables_match_their_locks() -> None:
    assert card_table().names[PAD_CARD] == RESERVED_CARD_NAMES[0]
    assert card_table().names[UNKNOWN_CARD] == RESERVED_CARD_NAMES[1]
    assert deck_table().id("ruby-storm") != deck_table().id("esper-goryos")
    assert parse_deck_table(DECK_IDS.read_text(), DECK_LOCK.read_text()) == deck_table()


def test_a_changed_row_fails() -> None:
    lines = _lines()
    lines[5] = lines[5].rstrip("\n") + " Renamed\n"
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
