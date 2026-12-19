"""The matrix stop rule: inspect a seat-cell every 250 bundles and stop at the target width."""

from collections.abc import Callable
from dataclasses import dataclass
from typing import Final, Protocol

import numpy as np
from numpy.typing import ArrayLike

from mtg_eval.intervals.betting import Bets, BettingSequence, Interval


@dataclass(frozen=True)
class _StopConstants:
    inspect_every: int = 250


STOP: Final = _StopConstants()


class IntervalSequence(Protocol):
    @property
    def interval(self) -> Interval: ...

    def update(self, values: ArrayLike) -> Interval: ...


@dataclass(frozen=True)
class StopRule:
    """`planned_count` tunes the betting sequence for that many bundles; see `betting.py`."""

    alpha: float
    half_width: float
    inspect_every: int = STOP.inspect_every
    planned_count: int | None = None


type SequenceFactory = Callable[[StopRule], IntervalSequence]


def betting_sequence(rule: StopRule) -> IntervalSequence:
    return BettingSequence(rule.alpha, bets=Bets(planned_count=rule.planned_count))


@dataclass(frozen=True)
class Stopped:
    interval: Interval
    reached_target: bool


def run_stop_rule(
    bundle_scores: ArrayLike, rule: StopRule, factory: SequenceFactory = betting_sequence
) -> Stopped:
    """Bundle scores in `[0, 1]`, in play order. Stops at the first inspection that reaches the
    target, or at the end of the data."""
    data = np.asarray(bundle_scores, dtype=np.float64)
    sequence = factory(rule)
    for start in range(0, data.size, rule.inspect_every):
        interval = sequence.update(data[start : start + rule.inspect_every])
        if interval.half_width <= rule.half_width:
            return Stopped(interval, reached_target=True)
    return Stopped(sequence.interval, reached_target=False)
