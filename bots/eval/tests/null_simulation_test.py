import math

import numpy as np
from numpy.typing import ArrayLike

from mtg_eval.intervals.betting import Interval
from mtg_eval.intervals.null_simulation import ClusteredBundles, Simulation, null_coverage
from mtg_eval.intervals.stopping import IntervalSequence, StopRule, run_stop_rule

RULE = StopRule(alpha=0.05, half_width=0.04, inspect_every=250)


def test_betting_stop_rule_demonstrates_coverage() -> None:
    # 300 repetitions with at most 4 misses keeps the exact 95% bound under 5%.
    coverage = null_coverage(ClusteredBundles(0.62), RULE, Simulation(4_000, 300, seed=11))
    assert coverage.demonstrated
    assert coverage.misses <= 4
    assert coverage.stopped_at_target == coverage.repetitions


def test_planned_bets_also_cover() -> None:
    rule = StopRule(alpha=0.05, half_width=0.03, planned_count=2_000)
    coverage = null_coverage(ClusteredBundles(0.4), rule, Simulation(4_000, 300, seed=12))
    assert coverage.demonstrated


# A one-standard-error normal interval covers about 68% of the time, far below the claimed 95%.
UNDERSIZED_Z = 1.0


class _UndersizedWald:
    def __init__(self, rule: StopRule) -> None:
        del rule
        self._data: list[float] = []

    @property
    def interval(self) -> Interval:
        values = np.asarray(self._data)
        error = UNDERSIZED_Z * values.std(ddof=1) / math.sqrt(values.size)
        return Interval(float(values.mean() - error), float(values.mean() + error), values.size)

    def update(self, values: ArrayLike) -> Interval:
        self._data.extend(np.asarray(values, dtype=np.float64).tolist())
        return self.interval


def _undersized(rule: StopRule) -> IntervalSequence:
    return _UndersizedWald(rule)


def test_simulation_catches_an_invalid_interval() -> None:
    coverage = null_coverage(
        ClusteredBundles(0.5), RULE, Simulation(4_000, 300, seed=13), factory=_undersized
    )
    assert not coverage.demonstrated
    assert coverage.miss_rate > 0.2


def test_clustered_bundles_have_the_known_mean() -> None:
    draws = ClusteredBundles(0.7).draw(np.random.default_rng(0), 200_000)
    assert abs(draws.mean() - 0.7) < 0.005
    assert set(np.unique(draws)) <= {0.0, 0.5, 1.0}


def test_stop_rule_reports_when_the_target_is_missed() -> None:
    stopped = run_stop_rule(np.full(500, 0.5), StopRule(0.05, 0.001))
    assert not stopped.reached_target
    assert stopped.interval.count == 500
