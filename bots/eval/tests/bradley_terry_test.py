import itertools

import numpy as np
import pytest
from scipy import special

from mtg_eval.elo.bradley_terry import Matchup, build_design, fit

PLAYERS = ("random", "purposeful", "bc", "ckpt")
DECKS = (8, 22, 3)
TRUE_SKILLS = {"random": 0.0, "purposeful": 1.2, "bc": 1.5, "ckpt": 2.1}
TRUE_DECKS = {8: 0.3, 22: -0.5, 3: 0.2}
TRUE_SEAT = 0.15


def _all_matchups() -> list[Matchup]:
    return [
        Matchup(a, x, b, y)
        for a, b in itertools.permutations(PLAYERS, 2)
        for x, y in itertools.product(DECKS, repeat=2)
    ]


def _truth(matchup: Matchup) -> float:
    logit = (
        TRUE_SKILLS[matchup.play_player]
        + TRUE_DECKS[matchup.play_deck]
        - TRUE_SKILLS[matchup.draw_player]
        - TRUE_DECKS[matchup.draw_deck]
        + TRUE_SEAT
    )
    return float(special.expit(logit))


def test_exact_rates_recover_the_terms() -> None:
    design = build_design(_all_matchups(), "random")
    rates = np.array([_truth(m) for m in design.matchups])
    terms = design.unpack(fit(design, np.full(rates.size, 1_000.0), rates))
    for player, skill in TRUE_SKILLS.items():
        assert terms.skills[player] == pytest.approx(skill, abs=1e-4)
    for deck, value in TRUE_DECKS.items():
        assert terms.decks[deck] == pytest.approx(value, abs=1e-4)
    assert terms.seat == pytest.approx(TRUE_SEAT, abs=1e-4)
    assert sum(terms.decks.values()) == pytest.approx(0.0, abs=1e-12)


def test_design_is_unique_and_sorted() -> None:
    matchups = _all_matchups()
    design = build_design([*matchups, *matchups], "random")
    assert len(design.matchups) == len(matchups)
    assert list(design.matchups) == sorted(matchups)
    assert design.free_players == ("bc", "ckpt", "purposeful")


def test_mirror_deck_terms_cancel() -> None:
    design = build_design([Matchup("a", 8, "b", 8)], "a")
    assert design.matrix.tolist() == [[-1.0, 1.0]]


def test_anchor_must_play() -> None:
    with pytest.raises(ValueError, match="anchor"):
        build_design([Matchup("a", 8, "b", 22)], "random")


def test_one_sided_results_stay_finite() -> None:
    design = build_design([Matchup("a", 8, "b", 8), Matchup("b", 8, "a", 8)], "a")
    parameters = fit(design, np.array([50.0, 50.0]), np.array([1.0, 0.0]))
    assert np.all(np.isfinite(parameters))
