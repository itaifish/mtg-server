"""The MTG Elo Project probability scale and the game-1 to match conversion.

The site's expected match win rate is `1 / (1 + 10^(-d / S))` with `S = 200 / log10(1.5)`, so a
200-point gap is a 60% match win. That equals `logistic(d ln(1.5) / 200)`, so one natural log-odds
unit displays as `200 / ln(1.5)` points.
"""

import math
from dataclasses import dataclass, field
from typing import Final

import numpy as np
from numpy.typing import ArrayLike, NDArray
from scipy import optimize

type Floats = NDArray[np.float64]


@dataclass(frozen=True)
class _ScaleConstants:
    reference_gap: float = 200.0
    reference_odds: float = 1.5
    random_anchor: float = 500.0
    s: float = field(init=False)
    points_per_natural_unit: float = field(init=False)

    def __post_init__(self) -> None:
        object.__setattr__(self, "s", self.reference_gap / math.log10(self.reference_odds))
        object.__setattr__(
            self, "points_per_natural_unit", self.reference_gap / math.log(self.reference_odds)
        )


SCALE: Final = _ScaleConstants()


def expected_match_win(gap: float) -> float:
    """The MTG Elo Project expected match win rate at a rating gap."""
    return 1 / (1 + 10 ** (-gap / SCALE.s))


def gap_for_match_win(rate: float) -> float:
    return SCALE.s * math.log10(rate / (1 - rate))


def to_points(natural: ArrayLike) -> Floats:
    return np.asarray(natural, dtype=np.float64) * SCALE.points_per_natural_unit


def to_pool_elo(natural: ArrayLike) -> Floats:
    """A skill in natural units relative to the pinned random bot."""
    return SCALE.random_anchor + to_points(natural)


def match_from_game(game_rate: ArrayLike) -> Floats:
    """Best of three with game win rate g, ignoring sideboarding and the seat switch:
    `g^2 (3 - 2g)`."""
    g = np.asarray(game_rate, dtype=np.float64)
    return g * g * (3 - 2 * g)


def game_from_match(match_rate: float) -> float:
    """The inverse of `match_from_game` on [0, 1]."""
    if not 0 <= match_rate <= 1:
        raise ValueError(f"{match_rate} is not a rate")
    if match_rate in (0.0, 1.0):
        return match_rate
    return float(optimize.brentq(lambda g: float(match_from_game(g)) - match_rate, 0.0, 1.0))
