"""The part table in the stamp: a reader accepts a part table that is a prefix of its table and
rejects one whose rows are numbered another way, as `stamp_parts_test.rs` checks in Rust."""

from dataclasses import replace

import pytest

from mtg_contract.features import feature_table
from mtg_contract.ids import TableMismatchError, card_table
from mtg_contract.names import StampKey
from mtg_contract.parts import part_table
from mtg_contract.stamp import Stamp, check_stamp, stamp_metadata
from mtg_contract.version import FEATURES_VERSION

OLDER_PARTS = 10


def _with_parts(rows: int, sha256: str) -> Stamp:
    return replace(
        Stamp.local(), card_parts=replace(Stamp.local().card_parts, rows=rows, sha256=sha256)
    )


def test_the_local_stamp_carries_the_part_table() -> None:
    pairs = Stamp.local().pairs()
    assert pairs[StampKey.CARD_PARTS_ROWS] == str(len(part_table().rows))
    assert pairs[StampKey.CARD_PARTS_SHA256] == part_table().stamp().sha256


def test_a_prefix_part_table_is_accepted_and_a_renumbered_one_is_not() -> None:
    older = part_table().prefix_stamp(OLDER_PARTS)
    check_stamp(stamp_metadata(_with_parts(older.rows, older.sha256)))
    renumbered = _with_parts(older.rows, Stamp.local().card_parts.sha256)
    with pytest.raises(TableMismatchError):
        check_stamp(stamp_metadata(renumbered))


def test_a_part_table_with_more_rows_than_the_build_is_rejected() -> None:
    newer = _with_parts(len(part_table().rows) + 1, Stamp.local().card_parts.sha256)
    with pytest.raises(TableMismatchError):
        newer.check(card_table(), feature_table(), part_table())


def test_parts_from_another_features_version_are_not_checked() -> None:
    renumbered = _with_parts(OLDER_PARTS, Stamp.local().card_parts.sha256)
    foreign = replace(renumbered, features_version=FEATURES_VERSION + 1)
    foreign.check(card_table(), feature_table(), part_table())
