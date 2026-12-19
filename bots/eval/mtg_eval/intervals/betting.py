"""Betting confidence sequences for the mean of bounded observations.

This is the hedged-capital sequence with the predictable plug-in bet of Waudby-Smith and Ramdas,
"Estimating means of bounded random variables by betting" (JRSS B, 2024), sections 4 and 5.
For each candidate mean m on a grid, a gambler bets on observations above m and another bets on
observations below m. Each capital process is a nonnegative martingale when m is the true mean,
so Ville's inequality bounds the chance that either ever reaches 1 / alpha. The interval is
every m whose capital is still below 1 / alpha. It is valid at every time at once, so it may be
checked as often as the stop rule likes.

Any bet chosen from earlier observations keeps the guarantee. The paper's default bet shrinks
like `1 / sqrt(t log t)` and suits an open-ended run. With `planned_count` the bet is tuned for
that many observations instead, the way the planning boundary tunes rho for one n. At 14,949 fair
coin flips and alpha 0.025 / 484, the default gives a half-width near 2.75 points and the
planned bet near 1.9 points.
"""

import math
from dataclasses import dataclass
from enum import Enum
from typing import Final

import numpy as np
from numpy.typing import ArrayLike, NDArray

type Floats = NDArray[np.float64]


@dataclass(frozen=True)
class _BettingConstants:
    # The paper's truncation c in (0, 1). A bet larger than c / m could lose more than the
    # gambler holds, and 1/2 is the paper's default.
    truncation: float = 0.5
    hedge_weight: float = 0.5
    prior_mean: float = 0.5
    prior_variance: float = 0.25
    grid_steps: int = 2_000
    chunk_rows: int = 512


BETTING: Final = _BettingConstants()


class Sidedness(Enum):
    """The number of capital processes that can reject a mean, which sets the bet size."""

    TWO_SIDED = 2
    UPPER = 1


@dataclass(frozen=True)
class Interval:
    low: float
    high: float
    count: int

    @property
    def half_width(self) -> float:
        return (self.high - self.low) / 2

    def contains(self, value: float) -> bool:
        return self.low <= value <= self.high


@dataclass(frozen=True)
class Bets:
    """How the gamblers bet. The grid has `grid_steps` cells over the range."""

    sidedness: Sidedness = Sidedness.TWO_SIDED
    planned_count: int | None = None
    grid_steps: int = BETTING.grid_steps


class BettingSequence:
    """Feed observations in `[lower, upper]` in order. `interval` is the running intersection.

    Each end of the interval is widened to the next rejected grid point, so the grid can only
    make the interval wider. When the latest set is empty or misses the running interval, the
    running interval stands.
    """

    def __init__(
        self,
        alpha: float,
        lower: float = 0.0,
        upper: float = 1.0,
        bets: Bets | None = None,
    ) -> None:
        if not 0 < alpha < 1 or not lower < upper:
            raise ValueError(f"alpha {alpha} or range [{lower}, {upper}] is not valid")
        chosen = Bets() if bets is None else bets
        grid_steps = chosen.grid_steps
        self._alpha = alpha
        self._lower = lower
        self._span = upper - lower
        self._sidedness = chosen.sidedness
        self._planned_count = chosen.planned_count
        self._grid = np.arange(1, grid_steps) / grid_steps
        self._edges = np.arange(0, grid_steps + 1) / grid_steps
        self._log_up = np.zeros_like(self._grid)
        self._log_down = np.zeros_like(self._grid)
        self._count = 0
        self._sum = 0.0
        self._sum_square_error = 0.0
        self._low = 0.0
        self._high = 1.0

    @property
    def count(self) -> int:
        return self._count

    @property
    def interval(self) -> Interval:
        return Interval(self._to_range(self._low), self._to_range(self._high), self._count)

    def _to_range(self, unit: float) -> float:
        return self._lower + unit * self._span

    def update(self, values: ArrayLike) -> Interval:
        data = (np.asarray(values, dtype=np.float64).ravel() - self._lower) / self._span
        if data.size and (data.min() < 0 or data.max() > 1):
            raise ValueError("an observation is outside the sequence's range")
        for start in range(0, data.size, BETTING.chunk_rows):
            self._absorb(data[start : start + BETTING.chunk_rows])
        if data.size:
            self._intersect()
        return self.interval

    def _bets(self, data: Floats) -> Floats:
        """The plug-in bet for each observation, from the observations before it only."""
        times = self._count + np.arange(1, data.size + 1)
        sums = self._sum + np.cumsum(data)
        means = (BETTING.prior_mean + sums) / (times + 1)
        square_errors = self._sum_square_error + np.cumsum((data - means) ** 2)
        variances = (BETTING.prior_variance + square_errors) / (times + 1)
        previous = np.concatenate(([self._variance()], variances[:-1]))
        log_level = math.log(self._sidedness.value / self._alpha)
        horizon = times * np.log1p(times) if self._planned_count is None else self._planned_count
        bets = np.sqrt(2 * log_level / (previous * horizon))
        self._sum = float(sums[-1])
        self._sum_square_error = float(square_errors[-1])
        return np.minimum(bets, BETTING.truncation)

    def _variance(self) -> float:
        return (BETTING.prior_variance + self._sum_square_error) / (self._count + 1)

    def _absorb(self, data: Floats) -> None:
        bets = self._bets(data)[:, None]
        grid = self._grid[None, :]
        excess = data[:, None] - grid
        up = np.minimum(bets, BETTING.truncation / grid)
        down = np.minimum(bets, BETTING.truncation / (1 - grid))
        self._log_up += np.log1p(up * excess).sum(axis=0)
        self._log_down += np.log1p(-down * excess).sum(axis=0)
        self._count += data.size

    def _capital(self) -> Floats:
        if self._sidedness is Sidedness.UPPER:
            return self._log_down
        weight = BETTING.hedge_weight
        return np.maximum(math.log(weight) + self._log_up, math.log(1 - weight) + self._log_down)

    def _intersect(self) -> None:
        kept = np.flatnonzero(self._capital() < math.log(1 / self._alpha))
        if kept.size == 0:
            return
        low = 0.0 if self._sidedness is Sidedness.UPPER else float(self._edges[kept[0]])
        high = float(self._edges[kept[-1] + 2])
        if max(low, self._low) <= min(high, self._high):
            self._low = max(low, self._low)
            self._high = min(high, self._high)
