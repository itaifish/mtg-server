"""Fixed-sample normal intervals with a Bonferroni split over a family of seat-cells."""

import math
from dataclasses import dataclass
from typing import Final

from scipy import stats


@dataclass(frozen=True)
class _FixedConstants:
    worst_case_variance: float = 0.25
    sides: int = 2


FIXED: Final = _FixedConstants()


def bonferroni_z(alpha: float, family: int) -> float:
    """The two-sided normal quantile for one member of a family that shares `alpha`."""
    return float(stats.norm.ppf(1 - alpha / (FIXED.sides * family)))


def fixed_half_width(
    games: int, alpha: float, family: int = 1, variance: float = FIXED.worst_case_variance
) -> float:
    return bonferroni_z(alpha, family) * math.sqrt(variance / games)


def fixed_sample_size(
    half_width: float,
    alpha: float,
    family: int = 1,
    variance: float = FIXED.worst_case_variance,
) -> int:
    """Games per seat-cell for a simultaneous half-width at a per-game score variance."""
    z = bonferroni_z(alpha, family)
    return math.ceil(z * z * variance / (half_width * half_width))
