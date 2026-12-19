import math

import pytest

from mtg_eval.elo.scale import (
    SCALE,
    expected_match_win,
    game_from_match,
    gap_for_match_win,
    match_from_game,
    to_points,
    to_pool_elo,
)


def test_scale_constants() -> None:
    assert SCALE.s == pytest.approx(1135.77, abs=0.01)
    assert SCALE.points_per_natural_unit == pytest.approx(493.26, abs=0.01)
    assert SCALE.random_anchor == 500


def test_two_hundred_points_is_sixty_percent() -> None:
    assert expected_match_win(200) == pytest.approx(0.6)


@pytest.mark.parametrize(
    ("rate", "gap"),
    [
        (0.5, 0),
        (0.525, 49),
        (0.55, 99),
        (0.575, 149),
        (0.6, 200),
        (0.625, 252),
        (0.65, 305),
        (0.675, 361),
        (0.7, 418),
        (0.725, 478),
        (0.75, 542),
    ],
)
def test_mtg_elo_project_faq_table(rate: float, gap: int) -> None:
    assert round(gap_for_match_win(rate)) == gap


def test_2000_against_1500() -> None:
    assert round(expected_match_win(500), 3) == 0.734


def test_natural_units_match_the_site_curve() -> None:
    natural = 0.7
    assert 1 / (1 + math.exp(-natural)) == pytest.approx(
        expected_match_win(float(to_points(natural)))
    )
    assert float(to_pool_elo(0.0)) == 500


def test_match_conversion() -> None:
    assert float(match_from_game(0.5)) == 0.5
    assert float(match_from_game(1.0)) == 1.0
    assert float(match_from_game(0.6)) == pytest.approx(0.648)
    # The plan: a 60% match rate needs about a 56.7% game rate.
    assert game_from_match(0.6) == pytest.approx(0.567, abs=5e-4)
    assert float(match_from_game(game_from_match(0.73))) == pytest.approx(0.73)
    assert game_from_match(0.0) == 0.0
