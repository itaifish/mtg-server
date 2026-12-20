"""The learner's fast path: padded numpy ONNX inputs straight from Arrow columns, with no
per-row Python objects. `collate.rs` defines the same arrays, and `fixtures/collate.json` pins
both. See `encoder.md`, ONNX inputs, for the rules."""

from __future__ import annotations

from collections.abc import Iterator
from dataclasses import dataclass, replace
from io import IOBase
from typing import Any

import numpy as np
import pyarrow as pa
from numpy.typing import NDArray
from pyarrow import ipc

from mtg_contract.ids import UNKNOWN_CARD
from mtg_contract.metadata import ShardMetadata
from mtg_contract.names import ColumnName
from mtg_contract.schema import trajectory_schema
from mtg_contract.spec import slot, spec

LINK_SLOTS = ("link", "link_second")
CARD_SLOT = "card_id"

type Ints = NDArray[np.int64]
type Floats = NDArray[np.float32]
type Bools = NDArray[np.bool_]


@dataclass(frozen=True)
class Padded:
    """The ONNX inputs of one batch, named as `schema.json` names them."""

    tokens_cat: Ints
    tokens_num: Floats
    token_mask: Bools
    cand_kind: Ints
    cand_card: Ints
    cand_part: Ints
    cand_ref: Ints
    cand_num: Floats
    cand_mask: Bools


@dataclass(frozen=True)
class TrajectoryArrays:
    """One episode's training columns. `behavior_logp` is None for behavior-cloning data."""

    inputs: Padded
    action: Ints
    behavior_logp: Floats | None
    reward: Floats
    terminal: Bools
    turn_cap: Bools
    game_step: Ints
    policy_version: int | None


def _list(batch: pa.RecordBatch, name: ColumnName) -> pa.ListArray[Any]:
    column = batch.column(name.value)
    if not isinstance(column, pa.ListArray):
        raise TypeError(f"column {name.value!r} is not a list")
    return column


def _positions(column: pa.ListArray[Any]) -> tuple[Ints, Ints, int]:
    """The row and in-row position of every list item, and the longest list."""
    offsets = column.offsets.to_numpy().astype(np.int64)
    lengths = np.diff(offsets)
    rows = np.repeat(np.arange(len(lengths)), lengths)
    starts = np.repeat(offsets[:-1] - offsets[0], lengths)
    within = np.arange(int(lengths.sum())) - starts
    return rows, within, int(lengths.max(initial=0))


def _flat(column: pa.ListArray[Any], width: int | None) -> NDArray[np.generic]:
    items = column.flatten()
    if width is None:
        return items.to_numpy(zero_copy_only=False)
    if not isinstance(items, pa.FixedSizeListArray):
        raise TypeError("the list items are not fixed-size lists")
    return items.flatten().to_numpy(zero_copy_only=False).reshape(-1, width)


def _clamp_cards(cards: Ints) -> Ints:
    capacity = spec().constants.CARD_CAPACITY
    return np.where((cards >= 0) & (cards < capacity), cards, UNKNOWN_CARD)


def clamp_cards(padded: Padded, rows: int) -> Padded:
    """The inputs for a checkpoint whose feature table has `rows` rows, as `Collated::clamp_cards`
    builds them in Rust: a card id at or above `rows` becomes `<unknown>` in the `card_id` slot
    of every token and in `cand_card`."""
    card_slot = slot(spec().cat_slots, CARD_SLOT).start
    tokens_cat = padded.tokens_cat.copy()
    cards = tokens_cat[:, :, card_slot]
    tokens_cat[:, :, card_slot] = np.where(cards >= rows, UNKNOWN_CARD, cards)
    cand_card = np.where(padded.cand_card >= rows, UNKNOWN_CARD, padded.cand_card)
    return replace(padded, tokens_cat=tokens_cat, cand_card=cand_card)


def collate_batch(batch: pa.RecordBatch) -> Padded:
    """Pads the observation columns of a trajectory, observation or parity batch."""
    constants = spec().constants
    shift = constants.REF_SHIFT
    size = batch.num_rows
    tokens = _list(batch, ColumnName.TOKENS_CAT)
    token_rows, token_cols, width_t = _positions(tokens)
    candidates = _list(batch, ColumnName.CAND_KIND)
    cand_rows, cand_cols, width_c = _positions(candidates)

    cat = _flat(tokens, constants.F_CAT).astype(np.int64)
    for name in LINK_SLOTS:
        cat[:, slot(spec().cat_slots, name).start] += shift
    card_slot = slot(spec().cat_slots, CARD_SLOT).start
    cat[:, card_slot] = _clamp_cards(cat[:, card_slot])

    padded = Padded(
        tokens_cat=np.zeros((size, width_t, constants.F_CAT), dtype=np.int64),
        tokens_num=np.zeros((size, width_t, constants.F_NUM), dtype=np.float32),
        token_mask=np.zeros((size, width_t), dtype=np.bool_),
        cand_kind=np.zeros((size, width_c), dtype=np.int64),
        cand_card=np.zeros((size, width_c), dtype=np.int64),
        cand_part=np.zeros((size, width_c), dtype=np.int64),
        cand_ref=np.zeros((size, width_c, constants.CAND_REFS), dtype=np.int64),
        cand_num=np.zeros((size, width_c, constants.CAND_NUM), dtype=np.float32),
        cand_mask=np.zeros((size, width_c), dtype=np.bool_),
    )
    padded.tokens_cat[token_rows, token_cols] = cat
    padded.tokens_num[token_rows, token_cols] = _flat(
        _list(batch, ColumnName.TOKENS_NUM), constants.F_NUM
    )
    padded.token_mask[token_rows, token_cols] = True
    padded.cand_kind[cand_rows, cand_cols] = _flat(candidates, None)
    padded.cand_card[cand_rows, cand_cols] = _clamp_cards(
        _flat(_list(batch, ColumnName.CAND_CARD), None).astype(np.int64)
    )
    padded.cand_part[cand_rows, cand_cols] = _flat(_list(batch, ColumnName.CAND_PART), None)
    refs = _flat(_list(batch, ColumnName.CAND_REF), constants.CAND_REFS).astype(np.int64)
    padded.cand_ref[cand_rows, cand_cols] = refs + shift
    padded.cand_num[cand_rows, cand_cols] = _flat(
        _list(batch, ColumnName.CAND_NUM), constants.CAND_NUM
    )
    padded.cand_mask[cand_rows, cand_cols] = True
    return padded


def _numbers(batch: pa.RecordBatch, name: ColumnName) -> NDArray[np.generic]:
    return batch.column(name.value).to_numpy(zero_copy_only=False)


def trajectory_arrays(batch: pa.RecordBatch) -> TrajectoryArrays:
    """The training columns of one episode batch. The exact checks live in `batch.py`."""
    if not batch.schema.remove_metadata().equals(trajectory_schema()):
        raise ValueError("the batch does not have the trajectory schema")
    logp = batch.column(ColumnName.BEHAVIOR_LOGP.value)
    versions = batch.column(ColumnName.POLICY_VERSION.value)
    version = versions[0].as_py() if batch.num_rows else None
    return TrajectoryArrays(
        inputs=collate_batch(batch),
        action=_numbers(batch, ColumnName.ACTION).astype(np.int64),
        behavior_logp=None if logp.null_count else logp.to_numpy(zero_copy_only=False),
        reward=_numbers(batch, ColumnName.REWARD).astype(np.float32),
        terminal=_numbers(batch, ColumnName.TERMINAL).astype(np.bool_),
        turn_cap=_numbers(batch, ColumnName.TURN_CAP).astype(np.bool_),
        game_step=_numbers(batch, ColumnName.GAME_STEP).astype(np.int64),
        policy_version=None if version is None else int(version),
    )


def read_shard_arrays(
    source: IOBase | pa.Buffer,
) -> tuple[ShardMetadata, Iterator[TrajectoryArrays]]:
    """Opens a shard, checks its stamp, and yields each episode's arrays."""
    reader = ipc.open_stream(source)
    metadata = ShardMetadata.from_map(reader.schema.metadata or {})
    return metadata, (trajectory_arrays(batch) for batch in reader)
