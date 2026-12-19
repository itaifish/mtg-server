"""The plan's sample sizes, as `plan-review-r3/check_numbers.py` computes them."""

import pytest

from mtg_eval.intervals.fixed import bonferroni_z, fixed_half_width, fixed_sample_size
from mtg_eval.intervals.normal_mixture import mixture_half_width, mixture_sample_size

HALF_WIDTH = 0.02
P_NINE_VARIANCE = 0.9 * 0.1


def test_pointwise_two_points_at_half() -> None:
    assert fixed_sample_size(HALF_WIDTH, 0.05) == 2_401


def test_pointwise_two_points_at_nine_tenths() -> None:
    assert fixed_sample_size(HALF_WIDTH, 0.05, variance=P_NINE_VARIANCE) == 865


@pytest.mark.parametrize(
    ("family", "fixed", "mixture"),
    [(462, 10_187, 14_888), (484, 10_242, 14_949), (231, 9_368, 13_982), (506, 10_295, 15_007)],
)
def test_simultaneous_family_at_sampling_alpha(family: int, fixed: int, mixture: int) -> None:
    assert fixed_sample_size(HALF_WIDTH, 0.025, family) == fixed
    assert mixture_sample_size(HALF_WIDTH, 0.025, family) == mixture


def test_mixture_at_nine_tenths() -> None:
    assert mixture_sample_size(HALF_WIDTH, 0.025, 484, P_NINE_VARIANCE) == 5_382


def test_mixture_pointwise() -> None:
    assert mixture_sample_size(HALF_WIDTH, 0.05) == 5_758


def test_z_values() -> None:
    assert bonferroni_z(0.05, 1) == pytest.approx(1.95996, abs=1e-5)
    assert bonferroni_z(0.025, 484) == pytest.approx(4.048, abs=1e-3)


def test_half_width_inverts_size() -> None:
    n = fixed_sample_size(HALF_WIDTH, 0.025, 462)
    assert fixed_half_width(n, 0.025, 462) <= HALF_WIDTH < fixed_half_width(n - 1, 0.025, 462)


def test_mixture_half_width_formula() -> None:
    # sqrt((0.25 n + rho) ln((0.25 n + rho) / (rho a^2))) / n at n = 100, rho = 10, a = 0.05.
    assert mixture_half_width(100, 0.05, 10.0) == pytest.approx(0.1592, abs=1e-4)
