"""`card_parts.csv` parses against its lock, as `parts.rs` reads it."""

from mtg_contract.parts import NO_PART, RESERVED_KEYS, UNKNOWN_PART, part_table, parts_header
from mtg_contract.spec import spec


def test_the_part_table_matches_its_lock_and_starts_with_the_reserved_rows() -> None:
    table = part_table()
    assert table.text.splitlines()[0] == parts_header()
    assert table.keys[NO_PART] == RESERVED_KEYS[NO_PART]
    assert table.keys[UNKNOWN_PART] == RESERVED_KEYS[UNKNOWN_PART]
    assert len(set(table.keys)) == len(table.keys) > len(RESERVED_KEYS)


def test_the_model_input_has_a_card_features_row_per_part() -> None:
    table = part_table()
    assert table.model_input().shape == (len(table.rows), spec().constants.F_CARD)
    assert not table.model_input()[NO_PART].any()
