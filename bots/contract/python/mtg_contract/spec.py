"""`schema.json`, parsed into typed values the other modules read."""

import json
from dataclasses import dataclass
from functools import cache
from pathlib import Path
from typing import Any

CONTRACT_DIR = Path(__file__).resolve().parents[2]
SCHEMA_PATH = CONTRACT_DIR / "schema.json"
ENCODER_PATH = CONTRACT_DIR / "encoder.md"
ENCODER_VERSION_LOCK = CONTRACT_DIR / "encoder_version.lock"

type Size = int | str
type ColumnType = str | dict[str, Any]

WIDTH_NAMES = ("F_CAT", "F_NUM", "CAND_NUM")
LIST_SEGMENTS = 2
"""The agent's list and the opponent's revealed cards each get `LIST_MAX_TOKENS` tokens."""


@dataclass(frozen=True)
class Constants:
    MAX_TOKENS: int
    LIST_MAX_TOKENS: int
    MAX_CANDIDATES: int
    CARD_CAPACITY: int
    DECK_TABLE_CAPACITY: int
    LIST_SHA256_BYTES: int
    TURN_CAP: int
    NO_REF: int
    REF_SHIFT: int
    MASKED_LOG_PROB: float
    EPISODE_ID_BYTES: int
    CAND_REFS: int
    F_CAT: int
    F_NUM: int
    CAND_NUM: int
    F_CARD: int
    STATE_MAX_TOKENS: int


@dataclass(frozen=True)
class Slot:
    name: str
    start: int
    width: int
    scale: float | None
    vocabulary: str | None


@dataclass(frozen=True)
class Vocabulary:
    capacity: int
    names: tuple[str, ...]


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
    pad: int | float | bool | None


@dataclass(frozen=True)
class CardFeatureLayout:
    fixed: tuple[str, ...]
    reserved_fixed: int
    path_buckets: int
    amount_buckets: int
    hashes_per_path: int
    hash_domain: str

    @property
    def width(self) -> int:
        return len(self.fixed) + self.reserved_fixed + self.path_buckets + self.amount_buckets


@dataclass(frozen=True)
class Parity:
    extra_columns: tuple[Column, ...]
    max_abs_diff: float
    max_kl: float
    top_gap: float


@dataclass(frozen=True)
class Spec:
    schema_version: int
    encoder_version: int
    features_version: int
    constants: Constants
    vocabularies: dict[str, Vocabulary]
    cat_slots: tuple[Slot, ...]
    num_slots: tuple[Slot, ...]
    cand_num_slots: tuple[Slot, ...]
    card_features: CardFeatureLayout
    stamp_keys: tuple[str, ...]
    metadata_keys: tuple[str, ...]
    columns: tuple[Column, ...]
    observation_columns: tuple[str, ...]
    privileged_columns: tuple[str, ...]
    parity: Parity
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
        return self.vocabularies[vocabulary].names.index(name)

    def name(self, vocabulary: str, code: int) -> str:
        names = self.vocabularies[vocabulary].names
        if not 0 <= code < len(names):
            raise ValueError(f"{vocabulary} has no code {code}")
        return names[code]


def _slots(raw: list[dict[str, Any]]) -> tuple[Slot, ...]:
    slots = []
    start = 0
    for entry in raw:
        span = int(entry.get("width", 1))
        slots.append(Slot(entry["name"], start, span, entry.get("scale"), entry.get("vocabulary")))
        start += span
    return tuple(slots)


def _width(slots: tuple[Slot, ...]) -> int:
    return sum(entry.width for entry in slots)


def _tensors(raw: list[dict[str, Any]]) -> tuple[Tensor, ...]:
    return tuple(
        Tensor(entry["name"], entry["dtype"], tuple(entry["shape"]), entry.get("pad"))
        for entry in raw
    )


def _columns(raw: list[dict[str, Any]]) -> tuple[Column, ...]:
    return tuple(
        Column(entry["name"], entry["type"], bool(entry.get("nullable", False))) for entry in raw
    )


def parse(text: str) -> Spec:
    raw = json.loads(text)
    cat_slots = _slots(raw["tokens"]["cat"])
    num_slots = _slots(raw["tokens"]["num"])
    cand_num_slots = _slots(raw["candidates"]["num"])
    widths = dict(
        zip(WIDTH_NAMES, map(_width, (cat_slots, num_slots, cand_num_slots)), strict=True)
    )
    parity = raw["parity"]
    features = raw["card_features"]
    layout = CardFeatureLayout(
        fixed=tuple(features["fixed"]),
        reserved_fixed=features["reserved_fixed"],
        path_buckets=features["path_buckets"],
        amount_buckets=features["amount_buckets"],
        hashes_per_path=features["hashes_per_path"],
        hash_domain=features["hash_domain"],
    )
    constants = raw["constants"]
    derived = {
        "F_CARD": layout.width,
        "STATE_MAX_TOKENS": constants["MAX_TOKENS"] - LIST_SEGMENTS * constants["LIST_MAX_TOKENS"],
    }
    return Spec(
        schema_version=raw["schema_version"],
        encoder_version=raw["encoder_version"],
        features_version=raw["features_version"],
        constants=Constants(**constants, **widths, **derived),
        vocabularies={
            key: Vocabulary(entry["capacity"], tuple(entry["names"]))
            for key, entry in raw["vocabularies"].items()
        },
        cat_slots=cat_slots,
        num_slots=num_slots,
        cand_num_slots=cand_num_slots,
        card_features=layout,
        stamp_keys=tuple(raw["stamp"]),
        metadata_keys=tuple(raw["trajectory"]["metadata"]),
        columns=_columns(raw["trajectory"]["columns"]),
        observation_columns=tuple(raw["observation"]["columns"]),
        privileged_columns=tuple(raw["privileged"]["columns"]),
        parity=Parity(
            _columns(parity["extra_columns"]),
            parity["max_abs_diff"],
            parity["max_kl"],
            parity["top_gap"],
        ),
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
