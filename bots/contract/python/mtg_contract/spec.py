"""`schema.json`, parsed into typed values the other modules read."""

import json
from dataclasses import dataclass
from functools import cache
from pathlib import Path
from typing import Any

CONTRACT_DIR = Path(__file__).resolve().parents[2]
SCHEMA_PATH = CONTRACT_DIR / "schema.json"
ENCODER_PATH = CONTRACT_DIR / "encoder.md"

type Size = int | str
type ColumnType = str | dict[str, Any]


@dataclass(frozen=True)
class Constants:
    F_CAT: int
    F_NUM: int
    CAND_NUM: int
    MAX_TOKENS: int
    MAX_DECKS: int
    TURN_CAP: int
    NO_REF: int
    MASKED_LOG_PROB: float
    EPISODE_ID_BYTES: int


@dataclass(frozen=True)
class Slot:
    name: str
    start: int
    width: int
    scale: float | None
    vocabulary: str | None


@dataclass(frozen=True)
class Column:
    name: str
    type: ColumnType
    nullable: bool


@dataclass(frozen=True)
class Tensor:
    name: str
    dtype: str
    shape: tuple[Size, ...]


@dataclass(frozen=True)
class Spec:
    schema_version: int
    constants: Constants
    vocabularies: dict[str, tuple[str, ...]]
    cat_slots: tuple[Slot, ...]
    num_slots: tuple[Slot, ...]
    cand_num_slots: tuple[Slot, ...]
    metadata_keys: tuple[str, ...]
    columns: tuple[Column, ...]
    observation_columns: tuple[str, ...]
    onnx_opset: int
    onnx_inputs: tuple[Tensor, ...]
    onnx_outputs: tuple[Tensor, ...]

    def size(self, size: Size) -> int:
        if isinstance(size, int):
            return size
        value = getattr(self.constants, size)
        if not isinstance(value, int):
            raise ValueError(f"constant {size} is not a size")
        return value

    def column(self, name: str) -> Column:
        for column in self.columns:
            if column.name == name:
                return column
        raise KeyError(f"schema.json has no column {name!r}")

    def code(self, vocabulary: str, name: str) -> int:
        return self.vocabularies[vocabulary].index(name)

    def name(self, vocabulary: str, code: int) -> str:
        names = self.vocabularies[vocabulary]
        if not 0 <= code < len(names):
            raise ValueError(f"{vocabulary} has no code {code}")
        return names[code]


def _slots(raw: list[dict[str, Any]], width: int, group: str) -> tuple[Slot, ...]:
    slots = []
    start = 0
    for entry in raw:
        span = int(entry.get("width", 1))
        slots.append(Slot(entry["name"], start, span, entry.get("scale"), entry.get("vocabulary")))
        start += span
    if start != width:
        raise ValueError(f"the {group} slots in schema.json do not add up to the declared width")
    return tuple(slots)


def _tensors(raw: list[dict[str, Any]]) -> tuple[Tensor, ...]:
    return tuple(Tensor(entry["name"], entry["dtype"], tuple(entry["shape"])) for entry in raw)


def parse(text: str) -> Spec:
    raw = json.loads(text)
    constants = Constants(**raw["constants"])
    return Spec(
        schema_version=raw["schema_version"],
        constants=constants,
        vocabularies={key: tuple(names) for key, names in raw["vocabularies"].items()},
        cat_slots=_slots(raw["tokens"]["cat"], constants.F_CAT, "cat"),
        num_slots=_slots(raw["tokens"]["num"], constants.F_NUM, "num"),
        cand_num_slots=_slots(raw["candidates"]["num"], constants.CAND_NUM, "candidate num"),
        metadata_keys=tuple(raw["trajectory"]["metadata"]),
        columns=tuple(
            Column(entry["name"], entry["type"], bool(entry.get("nullable", False)))
            for entry in raw["trajectory"]["columns"]
        ),
        observation_columns=tuple(raw["observation"]["columns"]),
        onnx_opset=raw["onnx"]["opset"],
        onnx_inputs=_tensors(raw["onnx"]["inputs"]),
        onnx_outputs=_tensors(raw["onnx"]["outputs"]),
    )


@cache
def spec() -> Spec:
    return parse(SCHEMA_PATH.read_text())


def slot(slots: tuple[Slot, ...], name: str) -> Slot:
    for entry in slots:
        if entry.name == name:
            return entry
    raise KeyError(f"schema.json has no slot {name!r}")
