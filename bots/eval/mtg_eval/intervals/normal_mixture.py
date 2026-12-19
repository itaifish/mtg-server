"""Planning sizes from the two-sided normal-mixture boundary (the plan's "Matchup matrix").

The plan sizes the anytime-valid matrix with `n = min over rho of the smallest n with
sqrt((v n + rho) ln((v n + rho) / (rho a^2))) / n <= h`. The betting sequence in `betting.py`
is the interval that publishes. This boundary only gives planning figures.
"""

import math
from dataclasses import dataclass
from typing import Final

import numpy as np

from mtg_eval.intervals.fixed import FIXED


@dataclass(frozen=True)
class _MixtureConstants:
    # rho runs over 10^(k / 20) for k in [-40, 120), the grid the plan's check script uses.
    rho_steps_per_decade: int = 20
    rho_first_step: int = -40
    rho_last_step: int = 120
    max_games: int = 10_000_000


MIXTURE: Final = _MixtureConstants()

RHO_GRID: Final = 10.0 ** (
    np.arange(MIXTURE.rho_first_step, MIXTURE.rho_last_step) / MIXTURE.rho_steps_per_decade
)


def mixture_half_width(
    games: int, alpha: float, rho: float, variance: float = FIXED.worst_case_variance
) -> float:
    intrinsic = variance * games + rho
    return math.sqrt(intrinsic * math.log(intrinsic / (rho * alpha * alpha))) / games


def _best_half_width(games: int, alpha: float, variance: float) -> float:
    intrinsic = variance * games + RHO_GRID
    widths = np.sqrt(intrinsic * np.log(intrinsic / (RHO_GRID * alpha * alpha))) / games
    return float(widths.min())


def mixture_sample_size(
    half_width: float,
    alpha: float,
    family: int = 1,
    variance: float = FIXED.worst_case_variance,
) -> int:
    """The smallest n whose boundary, with rho tuned for that n, is within `half_width`."""
    member_alpha = alpha / family
    low, high = 1, MIXTURE.max_games
    while low < high:
        middle = (low + high) // 2
        if _best_half_width(middle, member_alpha, variance) <= half_width:
            high = middle
        else:
            low = middle + 1
    return low
