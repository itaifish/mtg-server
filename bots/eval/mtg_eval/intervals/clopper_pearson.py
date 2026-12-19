"""Exact one-sided Clopper-Pearson bounds, and the timeout gate built on them.

The gate passes a seat-cell when the 95% upper bound on its timeout rate is at most 1%. At zero
timeouts that needs 299 games. At 2,401 games it allows at most 15 timeouts.
"""

from dataclasses import dataclass
from typing import Final

from scipy import stats


@dataclass(frozen=True)
class _GateConstants:
    max_rate: float = 0.01
    alpha: float = 0.05


TIMEOUT_GATE: Final = _GateConstants()


def upper_bound(events: int, trials: int, alpha: float = TIMEOUT_GATE.alpha) -> float:
    """The one-sided `1 - alpha` exact upper bound on a binomial rate."""
    if not 0 <= events <= trials or trials == 0:
        raise ValueError(f"{events} events in {trials} trials is not a binomial count")
    if events == trials:
        return 1.0
    return float(stats.beta.ppf(1 - alpha, events + 1, trials - events))


def passes(
    events: int,
    trials: int,
    max_rate: float = TIMEOUT_GATE.max_rate,
    alpha: float = TIMEOUT_GATE.alpha,
) -> bool:
    """The bound is at most `max_rate` exactly when P(X <= events | max_rate) <= alpha."""
    if not 0 <= events <= trials or trials == 0:
        raise ValueError(f"{events} events in {trials} trials is not a binomial count")
    return float(stats.binom.cdf(events, trials, max_rate)) <= alpha


def max_events(
    trials: int, max_rate: float = TIMEOUT_GATE.max_rate, alpha: float = TIMEOUT_GATE.alpha
) -> int:
    """The most events that still pass, or -1 when even zero fails."""
    passing = -1
    while passing + 1 <= trials and passes(passing + 1, trials, max_rate, alpha):
        passing += 1
    return passing


def min_trials_at_zero(
    max_rate: float = TIMEOUT_GATE.max_rate, alpha: float = TIMEOUT_GATE.alpha
) -> int:
    trials = 1
    while not passes(0, trials, max_rate, alpha):
        trials += 1
    return trials
