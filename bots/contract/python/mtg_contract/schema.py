"""The Arrow schemas, built from the column list in `schema.json`, as `schema.rs` builds them."""

from collections.abc import Callable
from functools import cache
from typing import Any

import pyarrow as pa

from mtg_contract.spec import Column, ColumnType, Spec, spec

LIST_ITEM = "item"
IPC_CONTINUATION_BYTES = 4
IPC_LENGTH_BYTES = 4

PRIMITIVES: dict[str, Callable[[], pa.DataType]] = {
    "bool": pa.bool_,
    "uint8": pa.uint8,
    "uint16": pa.uint16,
    "uint32": pa.uint32,
    "uint64": pa.uint64,
    "int32": pa.int32,
    "float32": pa.float32,
    "utf8": pa.utf8,
}


def _item(data_type: pa.DataType) -> pa.Field:
    return pa.field(LIST_ITEM, data_type, nullable=False)


def _list(contract: Spec, raw: dict[str, Any]) -> pa.DataType:
    return pa.list_(_item(data_type(contract, raw["list"])))


def _fixed_size_list(contract: Spec, raw: dict[str, Any]) -> pa.DataType:
    entry = raw["fixed_size_list"]
    return pa.list_(_item(data_type(contract, entry["item"])), contract.size(entry["size"]))


def _fixed_size_binary(contract: Spec, raw: dict[str, Any]) -> pa.DataType:
    return pa.binary(contract.size(raw["fixed_size_binary"]))


DICTIONARIES: dict[tuple[str, str], Callable[[], pa.DataType]] = {
    ("int32", "utf8"): lambda: pa.dictionary(pa.int32(), pa.utf8()),
}


def _dictionary(_contract: Spec, raw: dict[str, Any]) -> pa.DataType:
    entry = raw["dictionary"]
    return DICTIONARIES[(entry["index"], entry["value"])]()


COMPOUND: dict[str, Callable[[Spec, dict[str, Any]], pa.DataType]] = {
    "list": _list,
    "fixed_size_list": _fixed_size_list,
    "fixed_size_binary": _fixed_size_binary,
    "dictionary": _dictionary,
}


def data_type(contract: Spec, column_type: ColumnType) -> pa.DataType:
    if isinstance(column_type, str):
        return PRIMITIVES[column_type]()
    (kind,) = column_type
    return COMPOUND[kind](contract, column_type)


def _field(contract: Spec, column: Column) -> pa.Field:
    return pa.field(column.name, data_type(contract, column.type), nullable=column.nullable)


def build_trajectory_schema(contract: Spec) -> pa.Schema:
    return pa.schema([_field(contract, column) for column in contract.columns])


def build_observation_schema(contract: Spec) -> pa.Schema:
    return pa.schema(
        [_field(contract, contract.column(name)) for name in contract.observation_columns]
    )


@cache
def trajectory_schema() -> pa.Schema:
    return build_trajectory_schema(spec())


@cache
def observation_schema() -> pa.Schema:
    return build_observation_schema(spec())


def schema_message(schema: pa.Schema) -> bytes:
    """The flatbuffer of the IPC schema message, without the stream framing or padding."""
    framed = schema.serialize().to_pybytes()
    start = IPC_CONTINUATION_BYTES + IPC_LENGTH_BYTES
    return framed[start:]
