import numpy as np
import pytest
from numpy.typing import NDArray

from mtg_eval.intervals.betting import Bets, BettingSequence, Sidedness


def _coin(seed: int, count: int, rate: float = 0.5) -> NDArray[np.float64]:
    return np.random.default_rng(seed).binomial(1, rate, count).astype(np.float64)


def test_fixed_time_coverage() -> None:
    misses = 0
    for seed in range(200):
        interval = BettingSequence(0.1).update(_coin(seed, 400, 0.3))
        misses += not interval.contains(0.3)
    assert misses <= 20


def test_running_intersection_never_widens() -> None:
    sequence = BettingSequence(0.05)
    data = _coin(1, 5_000)
    previous = sequence.interval
    for start in range(0, data.size, 250):
        current = sequence.update(data[start : start + 250])
        assert previous.low <= current.low <= current.high <= previous.high
        previous = current
    assert sequence.count == 5_000


def test_chunking_does_not_change_the_capital() -> None:
    data = _coin(2, 3_000)
    whole = BettingSequence(0.05)
    whole.update(data)
    pieces = BettingSequence(0.05)
    for start in range(0, data.size, 77):
        pieces.update(data[start : start + 77])
    assert whole.interval.high == pytest.approx(pieces.interval.high)


def test_planned_bet_reaches_two_points_at_the_planning_size() -> None:
    # The plan's normal-mixture planning size for 484 seat-cells at sampling alpha 0.025.
    data = _coin(0, 14_949)
    planned = BettingSequence(0.025 / 484, bets=Bets(planned_count=14_949)).update(data)
    default = BettingSequence(0.025 / 484).update(data)
    assert planned.half_width <= 0.02 < default.half_width


def test_coarse_grid_contains_fine_grid() -> None:
    data = _coin(3, 2_000)
    coarse = BettingSequence(0.05, bets=Bets(grid_steps=200)).update(data)
    fine = BettingSequence(0.05, bets=Bets(grid_steps=20_000)).update(data)
    assert coarse.low <= fine.low <= fine.high <= coarse.high


def test_rescaled_range() -> None:
    unit = _coin(4, 1_000)
    scaled = BettingSequence(0.05, -1.0, 1.0).update(2 * unit - 1)
    plain = BettingSequence(0.05).update(unit)
    assert scaled.low == pytest.approx(2 * plain.low - 1)
    assert scaled.high == pytest.approx(2 * plain.high - 1)


def test_upper_bound_only() -> None:
    data = _coin(5, 2_000, 0.2)
    upper = BettingSequence(0.05, bets=Bets(Sidedness.UPPER)).update(data)
    two_sided = BettingSequence(0.05).update(data)
    assert upper.low == 0.0
    assert data.mean() < upper.high <= two_sided.high


def test_constant_data_shrinks_toward_its_value() -> None:
    interval = BettingSequence(0.05).update(np.full(5_000, 0.5))
    assert interval.contains(0.5)
    assert interval.half_width < 0.02


def test_rejects_out_of_range() -> None:
    with pytest.raises(ValueError, match="outside"):
        BettingSequence(0.05).update([1.5])
    with pytest.raises(ValueError, match="not valid"):
        BettingSequence(1.5)
