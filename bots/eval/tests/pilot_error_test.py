import numpy as np
import pytest

from mtg_eval.pilot_error import (
    PilotTerm,
    doubling_confirms,
    e_seat,
    gap_alpha,
    gap_z,
    lower_gain_bound,
    max_pilot_spread,
    probe_gap,
    publishes,
    replicate_multiplier,
    replicate_terms,
    saturated,
    upper_gain_bound,
)

SIDES = 2 * 231 + 22
INITS = 3


def test_gap_alpha_and_z() -> None:
    assert gap_alpha(SIDES, INITS) == pytest.approx(0.0125 / 2_904)
    assert gap_z(SIDES, INITS) == pytest.approx(4.449, abs=1e-3)


def test_replicate_multiplier() -> None:
    # t(1936, 1 - alpha_rep / 2) = 4.218 and 4.218 / sqrt(5) = 1.886.
    assert replicate_multiplier(484, 5) == pytest.approx(1.886, abs=1e-3)


def test_e_seat_matches_the_plan() -> None:
    assert e_seat(gap_z(SIDES, INITS), rho_pair=0.3) == 15_728


def test_max_pilot_spread_matches_the_plan() -> None:
    spread = max_pilot_spread(gap_z(SIDES, INITS), 0.3, 15_728, replicate_multiplier(484, 5))
    assert round(spread * 100, 2) == 1.33


def test_pilot_term_and_publish_rule() -> None:
    term = PilotTerm(u_x=0.02, u_y=0.03, h_rep=0.02)
    assert term.p == pytest.approx(0.05)
    assert publishes(term, saturated=True)
    assert not publishes(term, saturated=False)
    assert not publishes(PilotTerm(0.031, 0.0, 0.02), saturated=True)


def test_probe_gap_takes_the_largest_initialization() -> None:
    rng = np.random.default_rng(0)
    low = rng.choice([-1.0, 0.0, 1.0], 4_000, p=[0.3, 0.4, 0.3])
    high = rng.choice([-1.0, 0.0, 1.0], 4_000, p=[0.2, 0.4, 0.4])
    alpha = gap_alpha(SIDES, INITS)
    assert probe_gap([low, high], alpha) == upper_gain_bound(high, alpha)
    assert upper_gain_bound(high, alpha) > high.mean()


def test_gain_bounds_cover_a_known_mean() -> None:
    misses = 0
    rng = np.random.default_rng(1)
    for _ in range(100):
        d = rng.choice([-1.0, 0.0, 1.0], 1_000, p=[0.25, 0.4, 0.35])
        misses += not lower_gain_bound(d, 0.05) <= 0.1 <= upper_gain_bound(d, 0.05)
    assert misses <= 10


def test_pooled_replicate_term() -> None:
    rng = np.random.default_rng(2)
    rates = 0.5 + rng.normal(0, 0.02, (484, 5))
    sampling = np.full((484, 5), 0.0001)
    terms = replicate_terms(rates, sampling)
    spread = np.sqrt(rates.var(axis=1, ddof=1).mean() - 0.0001)
    assert all(term.pooled for term in terms)
    assert terms[0].s_pilot == pytest.approx(spread)
    assert terms[0].h_rep == pytest.approx(replicate_multiplier(484, 5) * spread)
    assert terms[0].degrees_of_freedom == 1_936


def test_sampling_noise_alone_gives_no_pilot_spread() -> None:
    rates = np.tile([0.5, 0.51, 0.49, 0.5, 0.5], (10, 1))
    terms = replicate_terms(rates, np.full(rates.shape, 0.01))
    assert terms[0].s_pilot == 0.0
    assert terms[0].h_rep == 0.0


def test_a_heterogeneous_cell_uses_its_variance() -> None:
    rates = np.full((484, 5), 0.5) + np.tile([0.01, -0.01, 0.0, 0.01, -0.01], (484, 1))
    rates[7] = [0.2, 0.8, 0.5, 0.3, 0.7]
    terms = replicate_terms(rates, np.zeros(rates.shape))
    assert not terms[7].pooled
    assert terms[7].degrees_of_freedom == 4
    # t(4, 1 - alpha_rep / 2) is 21.9.
    assert terms[7].h_rep == pytest.approx(21.88 * np.std(rates[7], ddof=1) / np.sqrt(5), rel=1e-3)
    assert terms[0].pooled


def test_saturation_check_both_sides() -> None:
    rng = np.random.default_rng(3)
    flat = [rng.choice([-1.0, 0.0, 1.0], 4_000, p=[0.3, 0.4, 0.3]) for _ in range(22)]
    assert saturated(flat)
    rising = [*flat[:-1], rng.choice([-1.0, 0.0, 1.0], 4_000, p=[0.2, 0.4, 0.4])]
    assert not saturated(rising)


def test_doubling_rule_both_sides() -> None:
    assert doubling_confirms([0.03, 0.04], [0.034, 0.04])
    assert not doubling_confirms([0.03, 0.04], [0.04, 0.04])


def test_replicate_shape_is_checked() -> None:
    with pytest.raises(ValueError, match="shape"):
        replicate_terms(np.zeros(5), np.zeros(5))
