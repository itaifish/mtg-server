import pytest

from mtg_eval.paired import Estimate
from mtg_eval.report.kill_rules import (
    FaultCounts,
    Rule,
    SideGains,
    StepSpend,
    Verdict,
    probe_rule,
    safety_rule,
    spend_rule,
    unit_cost_rule,
    uplift_rule,
)
from mtg_eval.report.unit_cost import UnitCosts
from mtg_eval.scores import SeatCell
from mtg_eval.uplift import Uplift

# The UNDER-2K expected units from the Experiment 1 spec, section 2.
EXPECTED = UnitCosts(
    decisions=193, trained=7_381, inferred=46_965, core_games=1.18, gpu_price=0.44, core_price=0.013
)


def _scaled(target: float) -> UnitCosts:
    """The expected units with the GPU price scaled so that U equals `target`."""
    gpu_only = UnitCosts(EXPECTED.decisions, EXPECTED.trained, EXPECTED.inferred, 1e30, 1.0, 0.0)
    cpu = (
        EXPECTED.dollars_per_million_games()
        - UnitCosts(
            EXPECTED.decisions,
            EXPECTED.trained,
            EXPECTED.inferred,
            EXPECTED.core_games,
            EXPECTED.gpu_price,
            0.0,
        ).dollars_per_million_games()
    )
    price = (target - cpu) / gpu_only.dollars_per_million_games()
    return UnitCosts(
        EXPECTED.decisions,
        EXPECTED.trained,
        EXPECTED.inferred,
        EXPECTED.core_games,
        price,
        EXPECTED.core_price,
    )


def test_expected_unit_cost_is_about_ten_dollars() -> None:
    assert EXPECTED.dollars_per_million_games() == pytest.approx(10.46, abs=0.01)


def test_k1_both_sides() -> None:
    assert unit_cost_rule(_scaled(42.0)).verdict is Verdict.PASS
    assert unit_cost_rule(_scaled(42.01)).verdict is Verdict.KILL
    assert unit_cost_rule(None).verdict is Verdict.NOT_MEASURED
    assert unit_cost_rule(EXPECTED).rule is Rule.K1


def _uplift(points: float) -> Uplift:
    estimate = Estimate(points / 100, 0.0, 1.0, 2_000)
    return Uplift(SeatCell(8, 22), estimate, estimate, estimate)


def test_k2_both_sides() -> None:
    assert uplift_rule([_uplift(10.01), _uplift(30.0)]).verdict is Verdict.PASS
    assert uplift_rule([_uplift(10.0), _uplift(30.0)]).verdict is Verdict.KILL
    assert uplift_rule([]).verdict is Verdict.NOT_MEASURED


def test_k3_both_sides() -> None:
    assert probe_rule([SideGains("s", None, 15.0)]).verdict is Verdict.PASS
    assert probe_rule([SideGains("s", 17.01, 15.01)]).verdict is Verdict.PASS
    assert probe_rule([SideGains("s", 17.0, 15.01)]).verdict is Verdict.KILL
    assert probe_rule([SideGains("s", 10.0, 16.0)]).verdict is Verdict.KILL


def test_k3_without_1m_probes() -> None:
    assert probe_rule([SideGains("s", None, 15.5)]).verdict is Verdict.NOT_MEASURED
    mixed = [SideGains("s", None, 15.5), SideGains("t", 10.0, 16.0)]
    assert probe_rule(mixed).verdict is Verdict.KILL
    assert probe_rule([]).verdict is Verdict.NOT_MEASURED


def test_k4_step_caps_both_sides() -> None:
    assert spend_rule([StepSpend("1", 0.4), StepSpend("3", 135.0)]).verdict is Verdict.PASS
    assert spend_rule([StepSpend("1", 0.4), StepSpend("3", 135.01)]).verdict is Verdict.KILL
    assert spend_rule([StepSpend("7", 499.99)]).verdict is Verdict.PASS
    assert spend_rule([]).verdict is Verdict.NOT_MEASURED


def test_k4_hard_stop() -> None:
    result = spend_rule([StepSpend("7", 500.0)])
    assert result.verdict is Verdict.KILL
    assert "hard stop" in result.detail


def test_k4_unknown_step() -> None:
    with pytest.raises(ValueError, match="step '8'"):
        spend_rule([StepSpend("8", 1.0)])


TESTS_PASSING = {"leak": True, "parity": True, "oracle": True}


def test_k5_fault_rate_both_sides() -> None:
    assert safety_rule(TESTS_PASSING, FaultCounts(10_000, 1, 0)).verdict is Verdict.PASS
    assert safety_rule(TESTS_PASSING, FaultCounts(9_999, 0, 1)).verdict is Verdict.KILL
    assert safety_rule(TESTS_PASSING, FaultCounts(20_000, 1, 1)).verdict is Verdict.PASS


def test_k5_failed_test() -> None:
    result = safety_rule(TESTS_PASSING | {"parity": False}, FaultCounts(10_000, 0, 0))
    assert result.verdict is Verdict.KILL
    assert "parity" in result.detail


def test_k5_unmeasured() -> None:
    assert safety_rule(TESTS_PASSING, FaultCounts(0, 0, 0)).verdict is Verdict.NOT_MEASURED
    assert safety_rule({}, FaultCounts(10_000, 0, 0)).verdict is Verdict.NOT_MEASURED


def test_fault_counts_add() -> None:
    assert FaultCounts(1, 2, 3) + FaultCounts(10, 20, 30) == FaultCounts(11, 22, 33)
