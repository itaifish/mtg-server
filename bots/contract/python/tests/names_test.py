from mtg_contract.names import ColumnName, MetadataKey
from mtg_contract.spec import spec


def test_column_names_match_schema_json_in_order() -> None:
    assert [name.value for name in ColumnName] == [column.name for column in spec().columns]


def test_metadata_keys_match_schema_json_in_order() -> None:
    assert [key.value for key in MetadataKey] == list(spec().metadata_keys)
