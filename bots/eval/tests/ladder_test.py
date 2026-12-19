import itertools

import numpy as np
import pytest
from scipy import special
from synthetic import GORYOS, STORM, simulate

from mtg_eval.elo.ladder import LadderOptions, RateScale, fit_ladder
from mtg_eval.elo.scale import SCALE, game_from_match
from mtg_eval.records import GameRecord
from mtg_eval.scores import SeatCell

PLAYERS = ("bot:random@1", "bot:purposeful@1", "bc-final", "milestone-2M")
ANCHOR = PLAYERS[0]
TRUE_SKILLS = dict(zip(PLAYERS, (0.0, 0.8, 1.1, 1.5), strict=True))
TRUE_DECKS = {STORM: -0.4, GORYOS: 0.4}
TRUE_SEAT = 0.2
CELLS = [SeatCell(a, b) for a, b in itertools.product((STORM, GORYOS), repeat=2)]


def _logit(play: str, draw: str, cell: SeatCell) -> float:
    return (
        TRUE_SKILLS[play]
        + TRUE_DECKS[cell.play_deck]
        - TRUE_SKILLS[draw]
        - TRUE_DECKS[cell.draw_deck]
        + TRUE_SEAT
    )


def _games(seed: int, bundles: int, extra: float = 0.0) -> list[GameRecord]:
    """Game-1 results whose converted match rates follow the true model. `extra` adds an
    advantage the model cannot explain to the play seat of Storm against Goryo's."""

    def play_win(play: str, draw: str, cell: SeatCell) -> float:
        bonus = extra if cell == SeatCell(STORM, GORYOS) else 0.0
        return game_from_match(float(special.expit(_logit(play, draw, cell) + bonus)))

    pairings = list(itertools.permutations(PLAYERS, 2))
    return simulate(np.random.default_rng(seed), CELLS, bundles, pairings, play_win)


@pytest.fixture(scope="module")
def ladder_games() -> list[GameRecord]:
    return _games(seed=5, bundles=250)


def test_synthetic_ratings_fall_inside_their_intervals() -> None:
    """Ten synthetic ladders with five estimated terms each. At 95% about 2.5 of the 50
    intervals miss. The seeds are fixed, so the count is exact for this code."""
    misses = 0
    for seed in range(10):
        ladder = fit_ladder(
            _games(seed=100 + seed, bundles=400), ANCHOR, LadderOptions(resamples=100, seed=seed)
        )
        truths = [
            (ladder.players[player], SCALE.random_anchor + skill * SCALE.points_per_natural_unit)
            for player, skill in TRUE_SKILLS.items()
            if player != ANCHOR
        ]
        truths.append((ladder.decks[STORM], TRUE_DECKS[STORM] * SCALE.points_per_natural_unit))
        truths.append((ladder.seat, TRUE_SEAT * SCALE.points_per_natural_unit))
        misses += sum(not rating.low <= truth <= rating.high for rating, truth in truths)
    assert misses <= 5


def test_point_fit_converges_to_the_truth() -> None:
    ladder = fit_ladder(_games(seed=9, bundles=3_000), ANCHOR, LadderOptions(resamples=1))
    for player, skill in TRUE_SKILLS.items():
        truth = SCALE.random_anchor + skill * SCALE.points_per_natural_unit
        assert abs(ladder.players[player].value - truth) < 40, player
    assert ladder.games == 3_000 * len(CELLS) * 12


def test_random_bot_is_pinned(ladder_games: list[GameRecord]) -> None:
    rating = fit_ladder(ladder_games, ANCHOR, LadderOptions(resamples=20)).players[ANCHOR]
    assert (rating.value, rating.low, rating.high) == (500.0, 500.0, 500.0)


def test_residuals_are_small_when_the_model_holds(ladder_games: list[GameRecord]) -> None:
    ladder = fit_ladder(ladder_games, ANCHOR, LadderOptions(resamples=1))
    assert set(ladder.residuals) == set(CELLS)
    assert max(abs(value) for value in ladder.residuals.values()) < 3.0


def test_residual_matrix_shows_an_unexplained_matchup() -> None:
    ladder = fit_ladder(_games(seed=6, bundles=250, extra=0.8), ANCHOR, LadderOptions(resamples=1))
    assert ladder.residuals[SeatCell(STORM, GORYOS)] > 3.0


def test_match_scale_fits_rates_unconverted() -> None:
    games = _games(seed=7, bundles=60)
    game_one = fit_ladder(games, ANCHOR, LadderOptions(resamples=1))
    match = fit_ladder(games, ANCHOR, LadderOptions(RateScale.MATCH, resamples=1))
    top = PLAYERS[-1]
    # Converting game rates to match rates stretches every gap.
    assert game_one.players[top].value - 500 > match.players[top].value - 500 > 0


def test_resampling_is_reproducible(ladder_games: list[GameRecord]) -> None:
    options = LadderOptions(resamples=10, seed=3)
    first = fit_ladder(ladder_games, ANCHOR, options)
    second = fit_ladder(ladder_games, ANCHOR, options)
    assert first == second
