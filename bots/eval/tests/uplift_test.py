import numpy as np
import pytest
from synthetic import GORYOS, PILOT, PURPOSEFUL, STORM, game, simulate

from mtg_eval.bundles import BundleError
from mtg_eval.records import GameRecord
from mtg_eval.scores import GameResult, SeatCell
from mtg_eval.uplift import uplift

CELL = SeatCell(STORM, GORYOS)
# t(3, 0.975) from tables.
T_3 = 3.182446305


def _known_bundles() -> list[GameRecord]:
    a = [GameResult.PLAY_WIN, GameResult.DRAW_WIN, GameResult.DRAW, GameResult.TIMEOUT]
    bp = [GameResult.DRAW_WIN, GameResult.DRAW_WIN, GameResult.DRAW_WIN, GameResult.PLAY_WIN]
    bd = [GameResult.PLAY_WIN] * 4
    return [
        record
        for b in range(4)
        for record in (
            game(CELL, b, PILOT, PILOT, a[b]),
            game(CELL, b, PURPOSEFUL, PILOT, bp[b]),
            game(CELL, b, PILOT, PURPOSEFUL, bd[b]),
        )
    ]


def test_known_uplift() -> None:
    # play differences [1, 0, 0.5, -0.5], draw differences [0, 1, 0.5, 0.5],
    # bundle uplifts [0.5, 0.5, 0.5, 0] with standard deviation 0.25.
    [result] = uplift(_known_bundles(), PILOT, PURPOSEFUL)
    assert result.cell == CELL
    assert result.both.mean == pytest.approx(0.375)
    assert result.both.half_width == pytest.approx(T_3 * 0.25 / 2)
    assert result.play.mean == pytest.approx(0.25)
    assert result.draw.mean == pytest.approx(0.5)
    assert result.both.points().mean == pytest.approx(37.5)
    assert result.both.count == 4


def test_missing_game_is_an_error() -> None:
    records = _known_bundles()[:-1]
    with pytest.raises(BundleError, match="bundle 3 has no checkpoint"):
        uplift(records, PILOT, PURPOSEFUL)


def test_repeated_game_is_an_error() -> None:
    records = _known_bundles()
    with pytest.raises(BundleError, match="two"):
        uplift([*records, records[0]], PILOT, PURPOSEFUL)


def test_simulated_uplift_intervals_cover_the_truth() -> None:
    # The pilot beats the purposeful bot 70% from either seat and splits its mirror, so the
    # expected uplift is 0.5 - 0.3 = 20 points.
    rates = {(PILOT, PILOT): 0.5, (PURPOSEFUL, PILOT): 0.3, (PILOT, PURPOSEFUL): 0.7}

    def play_win(play: str, draw: str, cell: SeatCell) -> float:
        del cell
        return rates[play, draw]

    rng = np.random.default_rng(3)
    pairings = [(PILOT, PILOT), (PURPOSEFUL, PILOT), (PILOT, PURPOSEFUL)]
    misses = 0
    repetitions = 200
    for _ in range(repetitions):
        [result] = uplift(simulate(rng, [CELL], 300, pairings, play_win), PILOT, PURPOSEFUL)
        misses += not result.both.low < 0.2 < result.both.high
    # The exact 99.9% binomial range of misses at a true 5% rate over 200 tries.
    assert 2 <= misses <= 21
