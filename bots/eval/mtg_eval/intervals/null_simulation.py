"""Null simulation of the stop rule: known rates, seed clustering, and the claimed coverage.

The plan requires this before bot results publish. Each simulated bundle draws a seed effect, a
per-bundle win probability from a beta distribution whose mean is the known rate, so the games
of one bundle are correlated the way games on one seed are. The bundle score is the mean of its
games.
"""

from dataclasses import dataclass
from typing import Final, Protocol

import numpy as np
from numpy.typing import NDArray

from mtg_eval.intervals import clopper_pearson
from mtg_eval.intervals.stopping import (
    SequenceFactory,
    StopRule,
    betting_sequence,
    run_stop_rule,
)


@dataclass(frozen=True)
class _NullConstants:
    games_per_bundle: int = 2
    concentration: float = 4.0
    confidence_alpha: float = 0.05


NULL: Final = _NullConstants()


class BundleSource(Protocol):
    @property
    def rate(self) -> float: ...

    def draw(self, rng: np.random.Generator, bundles: int) -> NDArray[np.float64]: ...


@dataclass(frozen=True)
class ClusteredBundles:
    """Win or loss games whose bundle-level win probability is Beta(rate k, (1 - rate) k)."""

    rate: float
    concentration: float = NULL.concentration
    games_per_bundle: int = NULL.games_per_bundle

    def draw(self, rng: np.random.Generator, bundles: int) -> NDArray[np.float64]:
        seed_rates = rng.beta(
            self.rate * self.concentration, (1 - self.rate) * self.concentration, bundles
        )
        wins = rng.binomial(self.games_per_bundle, seed_rates)
        return wins.astype(np.float64) / self.games_per_bundle


@dataclass(frozen=True)
class Coverage:
    repetitions: int
    misses: int
    stopped_at_target: int
    claimed_alpha: float

    @property
    def miss_rate(self) -> float:
        return self.misses / self.repetitions

    @property
    def miss_upper_bound(self) -> float:
        return clopper_pearson.upper_bound(self.misses, self.repetitions, NULL.confidence_alpha)

    @property
    def demonstrated(self) -> bool:
        """The exact 95% upper bound on the miss rate is at most the claimed alpha."""
        return clopper_pearson.passes(
            self.misses, self.repetitions, self.claimed_alpha, NULL.confidence_alpha
        )


@dataclass(frozen=True)
class Simulation:
    """Each repetition plays at most `max_bundles` bundles through the stop rule."""

    max_bundles: int
    repetitions: int
    seed: int


def null_coverage(
    source: BundleSource,
    rule: StopRule,
    simulation: Simulation,
    factory: SequenceFactory = betting_sequence,
) -> Coverage:
    rng = np.random.default_rng(simulation.seed)
    misses = 0
    stopped = 0
    for _ in range(simulation.repetitions):
        result = run_stop_rule(source.draw(rng, simulation.max_bundles), rule, factory)
        misses += not result.interval.contains(source.rate)
        stopped += result.reached_target
    return Coverage(simulation.repetitions, misses, stopped, rule.alpha)
