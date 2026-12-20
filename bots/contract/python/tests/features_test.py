from dataclasses import replace

import numpy as np
import pytest

from mtg_contract.features import feature_table, header, parse_feature_table
from mtg_contract.ids import UNKNOWN_CARD, TableMismatchError, TableStamp, card_table
from mtg_contract.spec import spec

UNKNOWN_COLUMN = "unknown_card"
PREFIX_ROWS = 3
LOG_INPUTS = (0, 1, -3, 20)


def test_the_table_covers_every_card_id_with_f_card_columns() -> None:
    table = feature_table()
    assert len(table.rows) == len(card_table().keys)
    assert all(len(row) == spec().constants.F_CARD for row in table.rows)
    unknown = spec().card_features.fixed.index(UNKNOWN_COLUMN)
    assert table.rows[UNKNOWN_CARD][unknown] == 1
    assert len(header().split(",")) == spec().constants.F_CARD + 1


def test_the_model_reads_a_signed_log_of_each_value() -> None:
    raw = (*LOG_INPUTS, *(0,) * (spec().constants.F_CARD - len(LOG_INPUTS)))
    table = replace(feature_table(), rows=(raw,))
    expected = np.sign(LOG_INPUTS) * np.log1p(np.abs(LOG_INPUTS))
    np.testing.assert_allclose(table.model_input()[0, : len(LOG_INPUTS)], expected, rtol=1e-6)


def test_a_prefix_is_accepted_and_an_edited_row_is_not() -> None:
    table = feature_table()
    table.check(table.prefix_stamp(PREFIX_ROWS))
    with pytest.raises(TableMismatchError):
        table.check(TableStamp(PREFIX_ROWS, "0" * 64))
    with pytest.raises(TableMismatchError):
        table.prefix_stamp(len(table.rows) + 1)


def test_a_table_that_does_not_match_its_lock_is_rejected() -> None:
    table = feature_table()
    with pytest.raises(ValueError, match="lock"):
        parse_feature_table(table.text, f"rows {len(table.rows)}\nsha256 {'0' * 64}\n")
