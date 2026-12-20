from dataclasses import replace

import pytest
from golden import golden_rows

from mtg_contract.features import feature_table
from mtg_contract.ids import TableMismatchError, card_table
from mtg_contract.observations import decode_observations, encode_observations
from mtg_contract.parts import part_table
from mtg_contract.spec import spec
from mtg_contract.stamp import Stamp, VersionMismatchError

OLDER_ROWS = 10


def test_the_stamp_keys_match_schema_json() -> None:
    assert list(Stamp.local().pairs()) == list(spec().stamp_keys)


def test_the_local_stamp_round_trips_and_checks() -> None:
    local = Stamp.local()
    read = Stamp.read(local.pairs().get)
    assert read == local
    read.check(card_table(), feature_table(), part_table())


def test_an_older_card_table_is_accepted_and_a_renumbered_one_is_not() -> None:
    older = replace(Stamp.local(), card_table=card_table().prefix_stamp(OLDER_ROWS))
    older.check(card_table(), feature_table(), part_table())
    renumbered = replace(
        older, card_table=replace(older.card_table, sha256=Stamp.local().card_table.sha256)
    )
    with pytest.raises(TableMismatchError):
        renumbered.check(card_table(), feature_table(), part_table())


def test_another_encoder_version_is_rejected() -> None:
    stale = replace(Stamp.local(), encoder_version=Stamp.local().encoder_version - 1)
    with pytest.raises(VersionMismatchError):
        stale.check(card_table(), feature_table(), part_table())


def test_a_request_stream_round_trips() -> None:
    rows = golden_rows()
    assert decode_observations(encode_observations(rows)) == rows


def test_feature_rows_are_checked_only_under_this_features_version() -> None:
    local = Stamp.local()
    foreign = replace(local, card_features=replace(local.card_features, sha256="0" * 64))
    with pytest.raises(TableMismatchError):
        foreign.check(card_table(), feature_table(), part_table())
    replace(foreign, features_version=local.features_version + 1).check(
        card_table(), feature_table(), part_table()
    )
