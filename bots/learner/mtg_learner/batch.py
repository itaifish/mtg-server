"""Episodes held in memory, and minibatches gathered from them with batch-maximum padding."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass, fields
from enum import Enum, auto
from typing import Any

import numpy as np
import torch
from mtg_contract.columnar import Padded, TrajectoryArrays
from numpy.typing import NDArray
from torch import Tensor

type Rows = NDArray[np.int64]


class Axis(Enum):
    TOKEN = auto()
    CANDIDATE = auto()
    ROW = auto()


FIELD_AXES = {
    "tokens_cat": Axis.TOKEN,
    "tokens_num": Axis.TOKEN,
    "token_mask": Axis.TOKEN,
    "cand_kind": Axis.CANDIDATE,
    "cand_card": Axis.CANDIDATE,
    "cand_part": Axis.CANDIDATE,
    "cand_ref": Axis.CANDIDATE,
    "cand_num": Axis.CANDIDATE,
    "cand_mask": Axis.CANDIDATE,
}
PADDED_FIELDS = tuple(entry.name for entry in fields(Padded))


@dataclass(frozen=True)
class Episode:
    """One seat's whole episode. The last row ends the game or reaches the turn cap."""

    arrays: TrajectoryArrays
    episode_id: bytes
    seat: int
    token_counts: Rows
    cand_counts: Rows

    @property
    def length(self) -> int:
        return len(self.arrays.action)

    @property
    def policy_version(self) -> int | None:
        version: int | None = self.arrays.policy_version
        return version

    @property
    def outcome(self) -> float:
        return float(self.arrays.reward[-1])


def make_episode(arrays: TrajectoryArrays, episode_id: bytes, seat: int) -> Episode:
    rows = len(arrays.action)
    if rows == 0:
        raise ValueError("an episode needs at least one row")
    ends = arrays.terminal | arrays.turn_cap
    if not bool(ends[-1]) or bool(ends[:-1].any()):
        raise ValueError("an episode ends on its last row and only there")
    return Episode(
        arrays=arrays,
        episode_id=episode_id,
        seat=seat,
        token_counts=arrays.inputs.token_mask.sum(axis=1).astype(np.int64),
        cand_counts=arrays.inputs.cand_mask.sum(axis=1).astype(np.int64),
    )


@dataclass(frozen=True)
class Selection:
    """Rows of one episode in a minibatch."""

    episode: int
    rows: Rows


def _widths(episodes: Sequence[Episode], selections: Sequence[Selection]) -> dict[Axis, int]:
    tokens = max(int(episodes[pick.episode].token_counts[pick.rows].max()) for pick in selections)
    cands = max(int(episodes[pick.episode].cand_counts[pick.rows].max()) for pick in selections)
    return {Axis.TOKEN: tokens, Axis.CANDIDATE: cands}


def gather(episodes: Sequence[Episode], selections: Sequence[Selection]) -> Padded:
    """Pads the selected rows to the largest token and candidate counts among them."""
    if not selections:
        raise ValueError("a minibatch needs at least one row")
    widths = _widths(episodes, selections)
    size = sum(len(pick.rows) for pick in selections)
    first = episodes[selections[0].episode].arrays.inputs
    out: dict[str, Any] = {}
    for name in PADDED_FIELDS:
        source = getattr(first, name)
        axis = FIELD_AXES[name]
        shape = (size,) if axis is Axis.ROW else (size, widths[axis], *source.shape[2:])
        out[name] = np.zeros(shape, dtype=source.dtype)
    start = 0
    for pick in selections:
        inputs = episodes[pick.episode].arrays.inputs
        stop = start + len(pick.rows)
        for name in PADDED_FIELDS:
            source = getattr(inputs, name)
            axis = FIELD_AXES[name]
            if axis is Axis.ROW:
                out[name][start:stop] = source[pick.rows]
                continue
            width = min(widths[axis], source.shape[1])
            out[name][start:stop, :width] = source[pick.rows, :width]
        start = stop
    return Padded(**out)


def to_tensors(padded: Padded, device: torch.device) -> tuple[Tensor, ...]:
    """The ONNX inputs in `schema.json` order."""
    return tuple(
        torch.from_numpy(np.ascontiguousarray(getattr(padded, name))).to(device, non_blocking=True)
        for name in PADDED_FIELDS
    )


@dataclass(frozen=True)
class FlatIndex:
    """Every row of a list of episodes, as (episode, row) pairs in episode order."""

    episode: Rows
    row: Rows

    @classmethod
    def of(cls, episodes: Sequence[Episode]) -> FlatIndex:
        lengths = np.array([episode.length for episode in episodes], dtype=np.int64)
        starts = np.concatenate([[0], np.cumsum(lengths)[:-1]])
        episode = np.repeat(np.arange(len(episodes), dtype=np.int64), lengths)
        row = np.arange(int(lengths.sum()), dtype=np.int64) - np.repeat(starts, lengths)
        return cls(episode, row)

    def __len__(self) -> int:
        return len(self.episode)

    def minibatch(self, flat: Rows) -> Minibatch:
        """Groups flat row positions by episode. `Minibatch.flat` gives the gathered row order."""
        picked = flat[np.argsort(self.episode[flat], kind="stable")]
        episodes = self.episode[picked]
        bounds = np.flatnonzero(np.diff(episodes)) + 1
        selections = [
            Selection(int(episodes[group[0]]), self.row[picked[group]])
            for group in np.split(np.arange(len(picked)), bounds)
        ]
        return Minibatch(selections, picked)


@dataclass(frozen=True)
class Minibatch:
    selections: list[Selection]
    flat: Rows


def token_counts(episodes: Sequence[Episode]) -> Rows:
    """The token count of every row, in `FlatIndex` order."""
    return np.concatenate([episode.token_counts for episode in episodes])


def split_by_padded_tokens(flat: Rows, tokens: Rows, budget: int) -> list[Rows]:
    """Splits flat row positions into groups whose row count times widest token count is at
    most `budget`. A row wider than `budget` gets a group with no other row.

    Rows go in order of token count, so each group pads to a width close to its rows. For
    example, with a budget of 1,000, 20 rows of 30 tokens and 10 rows of 90 tokens make one
    group of the 20 short rows (600) and one of the 10 long rows (900).
    """
    ordered = flat[np.argsort(tokens[flat], kind="stable")]
    groups: list[Rows] = []
    start = 0
    for end in range(1, len(ordered) + 1):
        if end - start > 1 and (end - start) * int(tokens[ordered[end - 1]]) > budget:
            groups.append(ordered[start : end - 1])
            start = end - 1
    if start < len(ordered):
        groups.append(ordered[start:])
    return groups
