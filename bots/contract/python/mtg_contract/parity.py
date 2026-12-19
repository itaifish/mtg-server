"""The Rust and PyTorch parity gate, as `parity.rs` defines it."""

import math
from collections.abc import Sequence
from dataclasses import dataclass

from mtg_contract.sampling import masked_log_softmax
from mtg_contract.spec import spec


@dataclass(frozen=True)
class RowParity:
    max_abs_diff: float
    kl: float
    top_agrees: bool


@dataclass(frozen=True)
class Tolerance:
    max_abs_diff: float
    max_kl: float
    top_gap: float

    @classmethod
    def from_spec(cls) -> "Tolerance":
        parity = spec().parity
        return cls(parity.max_abs_diff, parity.max_kl, parity.top_gap)

    def passes(self, row: RowParity) -> bool:
        return row.max_abs_diff <= self.max_abs_diff and row.kl <= self.max_kl and row.top_agrees


def _top_two(values: Sequence[float]) -> tuple[int, float]:
    order = sorted(range(len(values)), key=lambda index: (-values[index], index))
    gap = values[order[0]] - values[order[1]] if len(order) > 1 else math.inf
    return order[0], gap


def compare_row(
    expected_logits: Sequence[float],
    actual_logits: Sequence[float],
    expected_value: float,
    actual_value: float,
    tolerance: Tolerance,
) -> RowParity:
    """Compares one row whose logits are all legal candidates."""
    if len(expected_logits) != len(actual_logits):
        raise ValueError(f"{len(actual_logits)} logits but {len(expected_logits)} expected")
    legal = [True] * len(expected_logits)
    expected = masked_log_softmax(expected_logits, legal)
    actual = masked_log_softmax(actual_logits, legal)
    diffs = [abs(left - right) for left, right in zip(expected, actual, strict=True)]
    max_abs_diff = max([abs(expected_value - actual_value), *diffs])
    kl = max(
        0.0,
        sum(math.exp(left) * (left - right) for left, right in zip(expected, actual, strict=True)),
    )
    expected_top, gap = _top_two(expected)
    actual_top, _ = _top_two(actual)
    return RowParity(max_abs_diff, kl, gap <= tolerance.top_gap or expected_top == actual_top)
