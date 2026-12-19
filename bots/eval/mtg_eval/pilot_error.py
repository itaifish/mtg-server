"""The probe-screened pilot term `P` of BOT-TRAINING-PLAN.md, "Pilot uplift and best-response
probes".

For a seat-cell, `P = max(U_X, U_Y) + H_rep`. `U_X` is the largest, over the k probe
initializations of side X, of the one-sided betting upper bound on the mean paired gain. `H_rep`
bounds the training-seed uncertainty of the mean over R main replicates. `P` bounds the
probe-class pilot error only. The true pilot error can be larger, and nothing here bounds that.
"""

import math
from collections.abc import Sequence
from dataclasses import dataclass
from typing import Final

import numpy as np
from numpy.typing import ArrayLike, NDArray
from scipy import stats

from mtg_eval.intervals.betting import Bets, BettingSequence, Sidedness


@dataclass(frozen=True)
class _PilotConstants:
    family_alpha: float = 0.05
    sampling_alpha: float = 0.025
    gap_alpha: float = 0.0125
    replicate_alpha: float = 0.0125
    gap_endpoints: int = 2
    table_dimensions: int = 2
    gain_low: float = -1.0
    gain_high: float = 1.0
    default_tau: float = 0.05
    # The expected maximum of three independent standard normals, for k = 3 initializations.
    expected_max_of_three: float = 0.85
    pair_variance: float = 0.5
    # A probe that gains more than this from 4 x B_probe shows that B_probe is not saturated.
    saturation_increase: float = 0.01
    saturation_alpha: float = 0.05
    # Doubling B_probe confirms it when the mean slice gain rises by less than this.
    doubling_increase: float = 0.005


PILOT: Final = _PilotConstants()

type Floats = NDArray[np.float64]


def gap_alpha(sides: int, inits: int, budget: float = PILOT.gap_alpha) -> float:
    """`0.0125 / (2 x sides x k)`: two seats per side, k initializations."""
    return budget / (PILOT.gap_endpoints * sides * inits)


def gap_z(sides: int, inits: int, budget: float = PILOT.gap_alpha) -> float:
    """The one-sided planning z at the gap alpha, 4.45 for 484 sides and k = 3."""
    return float(stats.norm.ppf(1 - gap_alpha(sides, inits, budget)))


def upper_gain_bound(differences: ArrayLike, alpha: float) -> float:
    """The one-sided betting upper bound on the mean of paired differences in [-1, 1].

    The bet is tuned for the number of pairs, which the manifest fixes in advance as `E_seat`.
    """
    data = np.asarray(differences, dtype=np.float64)
    bets = Bets(Sidedness.UPPER, planned_count=data.size)
    return BettingSequence(alpha, PILOT.gain_low, PILOT.gain_high, bets).update(data).high


def lower_gain_bound(differences: ArrayLike, alpha: float) -> float:
    return -upper_gain_bound(-np.asarray(differences, dtype=np.float64), alpha)


def probe_gap(initializations: Sequence[ArrayLike], alpha: float) -> float:
    """`U_X`: the largest upper bound over the side's probe initializations."""
    if not initializations:
        raise ValueError("a side needs at least one probe initialization")
    return max(upper_gain_bound(differences, alpha) for differences in initializations)


@dataclass(frozen=True)
class ReplicateTerm:
    h_rep: float
    s_pilot: float
    degrees_of_freedom: int
    pooled: bool


def replicate_terms(
    rates: ArrayLike, sampling_variances: ArrayLike, budget: float = PILOT.replicate_alpha
) -> list[ReplicateTerm]:
    """`H_rep` for each seat-cell from its R replicate rates and their sampling variances.

    Rows are seat-cells and columns are replicates. A seat-cell whose replicate variance is
    above the pooled variance by an F test at `alpha_rep` uses that seat-cell's variance with
    R - 1 degrees of freedom. In practice that blanks it.
    """
    rate_table = np.asarray(rates, dtype=np.float64)
    variance_table = np.asarray(sampling_variances, dtype=np.float64)
    if rate_table.ndim != PILOT.table_dimensions or rate_table.shape != variance_table.shape:
        raise ValueError("rates and sampling variances need the same (seat-cells, R) shape")
    cells, replicates = rate_table.shape
    alpha_rep = budget / cells
    cell_variances = rate_table.var(axis=1, ddof=1)
    pooled_variance = float(cell_variances.mean())
    pooled_df = cells * (replicates - 1)
    pooled_spread = math.sqrt(max(0.0, pooled_variance - float(variance_table.mean())))
    pooled_t = float(stats.t.ppf(1 - alpha_rep / 2, pooled_df))
    f_limit = float(stats.f.ppf(1 - alpha_rep, replicates - 1, pooled_df))
    cell_t = float(stats.t.ppf(1 - alpha_rep / 2, replicates - 1))
    root = math.sqrt(replicates)
    terms: list[ReplicateTerm] = []
    for cell in range(cells):
        if pooled_variance > 0 and cell_variances[cell] / pooled_variance > f_limit:
            spread = math.sqrt(
                max(0.0, float(cell_variances[cell]) - float(variance_table[cell].mean()))
            )
            terms.append(ReplicateTerm(cell_t * spread / root, spread, replicates - 1, False))
        else:
            terms.append(
                ReplicateTerm(pooled_t * pooled_spread / root, pooled_spread, pooled_df, True)
            )
    return terms


def replicate_multiplier(
    cells: int, replicates: int, budget: float = PILOT.replicate_alpha
) -> float:
    """`t(cells (R - 1), 1 - alpha_rep / 2) / sqrt(R)`, 1.89 at 484 seat-cells and R = 5."""
    alpha_rep = budget / cells
    return float(stats.t.ppf(1 - alpha_rep / 2, cells * (replicates - 1))) / math.sqrt(replicates)


@dataclass(frozen=True)
class PilotTerm:
    u_x: float
    u_y: float
    h_rep: float

    @property
    def p(self) -> float:
        return max(self.u_x, self.u_y) + self.h_rep


def publishes(term: PilotTerm, saturated: bool, tau: float = PILOT.default_tau) -> bool:
    """A cell publishes only when `P` is at most `tau` and the saturation check passes."""
    return saturated and term.p <= tau


def saturated(increases: Sequence[ArrayLike], alpha: float = PILOT.saturation_alpha) -> bool:
    """The 4 x B_probe check. Each entry holds one sampled side's paired differences, the probe
    at 4 x B_probe minus the probe at B_probe. `alpha` is split over the sampled sides."""
    side_alpha = alpha / len(increases)
    return all(
        lower_gain_bound(differences, side_alpha) <= PILOT.saturation_increase
        for differences in increases
    )


def doubling_confirms(gains_at_budget: ArrayLike, gains_at_double: ArrayLike) -> bool:
    """Phase 3: doubling B_probe raises the mean slice gain by less than 0.5 points."""
    before = np.asarray(gains_at_budget, dtype=np.float64)
    after = np.asarray(gains_at_double, dtype=np.float64)
    return float((after - before).mean()) < PILOT.doubling_increase


def e_seat(z_gap: float, rho_pair: float, tau: float = PILOT.default_tau) -> int:
    """`ceil(0.5 ((z_gap + 0.85) / (tau / 2))^2 (1 - rho_pair))` evaluation games per seat."""
    ratio = (z_gap + PILOT.expected_max_of_three) / (tau / 2)
    return math.ceil(PILOT.pair_variance * ratio * ratio * (1 - rho_pair))


def max_pilot_spread(
    z_gap: float,
    rho_pair: float,
    games: int,
    multiplier: float,
    tau: float = PILOT.default_tau,
) -> float:
    """The largest pooled `s_pilot` that leaves `P <= tau` when the probe gap sits at its
    expected floor with `games` paired games per seat."""
    floor = (z_gap + PILOT.expected_max_of_three) * math.sqrt(
        PILOT.pair_variance * (1 - rho_pair) / games
    )
    return max(0.0, tau - floor) / multiplier
