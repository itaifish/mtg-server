"""Means of paired differences with a Student t interval."""

from dataclasses import dataclass
from typing import Final

import numpy as np
from numpy.typing import ArrayLike
from scipy import stats

from mtg_eval.scores import to_points


@dataclass(frozen=True)
class _PairedConstants:
    confidence: float = 0.95
    min_pairs: int = 2


PAIRED: Final = _PairedConstants()


@dataclass(frozen=True)
class Estimate:
    """A mean with a two-sided interval, all in score units (a win is 1)."""

    mean: float
    low: float
    high: float
    count: int

    @property
    def half_width(self) -> float:
        return (self.high - self.low) / 2

    def points(self) -> "Estimate":
        return Estimate(to_points(self.mean), to_points(self.low), to_points(self.high), self.count)


def t_interval(values: ArrayLike, confidence: float = PAIRED.confidence) -> Estimate:
    """The mean and its t interval with n - 1 degrees of freedom."""
    data = np.asarray(values, dtype=np.float64)
    count = data.size
    if count < PAIRED.min_pairs:
        raise ValueError(f"a t interval needs at least {PAIRED.min_pairs} values, got {count}")
    mean = float(data.mean())
    error = float(data.std(ddof=1)) / np.sqrt(count)
    quantile = float(stats.t.ppf(1 - (1 - confidence) / 2, count - 1))
    margin = quantile * error
    return Estimate(mean, float(mean - margin), float(mean + margin), count)
