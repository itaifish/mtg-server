import pytest

from mtg_eval.intervals import clopper_pearson


def test_zero_events_needs_299_games() -> None:
    assert clopper_pearson.min_trials_at_zero() == 299
    assert clopper_pearson.passes(0, 299)
    assert not clopper_pearson.passes(0, 298)


def test_at_most_15_timeouts_in_2401() -> None:
    assert clopper_pearson.max_events(2_401) == 15
    assert clopper_pearson.passes(15, 2_401)
    assert not clopper_pearson.passes(16, 2_401)


@pytest.mark.parametrize(("trials", "events"), [(1_200, 6), (4_802, 36), (10_000, 83)])
def test_check_script_table(trials: int, events: int) -> None:
    assert clopper_pearson.max_events(trials) == events


def test_bound_and_gate_agree() -> None:
    for events in range(20):
        bound = clopper_pearson.upper_bound(events, 2_401)
        assert (bound <= 0.01) == clopper_pearson.passes(events, 2_401)


def test_zero_event_bound_is_closed_form() -> None:
    assert clopper_pearson.upper_bound(0, 299) == pytest.approx(1 - 0.05 ** (1 / 299))


def test_edges() -> None:
    assert clopper_pearson.upper_bound(5, 5) == 1.0
    assert clopper_pearson.max_events(10) == -1
    with pytest.raises(ValueError, match="binomial"):
        clopper_pearson.upper_bound(3, 2)
