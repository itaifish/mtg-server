from mtg_contract.names import ColumnName, MetadataKey, ParityColumn, StampKey
from mtg_contract.spec import spec


def test_column_names_match_schema_json_in_order() -> None:
    assert [name.value for name in ColumnName] == [column.name for column in spec().columns]


def test_metadata_and_stamp_keys_match_schema_json_in_order() -> None:
    assert [key.value for key in MetadataKey] == list(spec().metadata_keys)
    assert [key.value for key in StampKey] == list(spec().stamp_keys)


def test_parity_columns_match_schema_json() -> None:
    assert [name.value for name in ParityColumn] == [
        column.name for column in spec().parity.extra_columns
    ]
