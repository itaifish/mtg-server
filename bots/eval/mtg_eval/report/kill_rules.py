"""Kill criteria K1 to K5 of Experiment 1. Any one that fires stops the experiment."""

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from enum import StrEnum
from types import MappingProxyType
from typing import Final

from mtg_eval.report.unit_cost import UnitCosts
from mtg_eval.scores import to_points
from mtg_eval.uplift import Uplift


@dataclass(frozen=True)
class _KillConstants:
    max_unit_cost: float = 42.0
    min_uplift_points: float = 10.0
    max_probe_gain_points: float = 15.0
    min_probe_shrink_points: float = 2.0
    hard_stop_dollars: float = 500.0
    # At most one refusal or oracle fault per this many decisions.
    decisions_per_fault: int = 10_000


KILL: Final = _KillConstants()

# The most the run may have spent when each step ends. These are the spec's section 2 caps
# scaled by 500 / 130, so the last step's cap is the $500 limit, rounded to $5.
STEP_CAPS: Final = MappingProxyType(
    {
        "0": 0.0,
        "1": 20.0,
        "2": 60.0,
        "3": 135.0,
        "4": 230.0,
        "5": 345.0,
        "6a": 500.0,
        "6b": 500.0,
        "7": 500.0,
    }
)


class Rule(StrEnum):
    K1 = "K1"
    K2 = "K2"
    K3 = "K3"
    K4 = "K4"
    K5 = "K5"


class Verdict(StrEnum):
    PASS = "pass"
    KILL = "kill"
    NOT_MEASURED = "not_measured"


@dataclass(frozen=True)
class RuleResult:
    rule: Rule
    verdict: Verdict
    detail: str


def unit_cost_rule(costs: UnitCosts | None) -> RuleResult:
    if costs is None:
        return RuleResult(Rule.K1, Verdict.NOT_MEASURED, "no unit-cost file")
    u = costs.dollars_per_million_games()
    verdict = Verdict.KILL if u > KILL.max_unit_cost else Verdict.PASS
    return RuleResult(
        Rule.K1, verdict, f"U is ${u:.2f} per million games, limit ${KILL.max_unit_cost:.0f}"
    )


def uplift_rule(uplifts: Sequence[Uplift]) -> RuleResult:
    if not uplifts:
        return RuleResult(Rule.K2, Verdict.NOT_MEASURED, "no uplift games")
    failing = [u for u in uplifts if to_points(u.both.mean) <= KILL.min_uplift_points]
    lowest = min(uplifts, key=lambda u: u.both.mean)
    detail = (
        f"lowest uplift {to_points(lowest.both.mean):.2f} points in seat-cell "
        f"{lowest.cell.label()}, limit above {KILL.min_uplift_points:.0f}; "
        f"{len(failing)} of {len(uplifts)} seat-cells at or below it"
    )
    return RuleResult(Rule.K2, Verdict.KILL if failing else Verdict.PASS, detail)


@dataclass(frozen=True)
class SideGains:
    """Probe gains in points. `at_1m` is None when the 1M probes were dropped."""

    side: str
    at_1m: float | None
    at_2m: float


def _side_kills(gains: SideGains) -> bool | None:
    if gains.at_2m <= KILL.max_probe_gain_points:
        return False
    if gains.at_1m is None:
        return None
    return gains.at_2m > gains.at_1m - KILL.min_probe_shrink_points


def probe_rule(sides: Sequence[SideGains]) -> RuleResult:
    """A side kills when it gains more than 15 points at 2M and its 2M gain is not at least 2
    points below its 1M gain. A side over 15 points with no 1M probe cannot be decided."""
    if not sides:
        return RuleResult(Rule.K3, Verdict.NOT_MEASURED, "no probe games")
    outcomes = {gains.side: _side_kills(gains) for gains in sides}
    killing = [side for side, kills in outcomes.items() if kills]
    undecided = [side for side, kills in outcomes.items() if kills is None]
    if killing:
        return RuleResult(Rule.K3, Verdict.KILL, f"sides {', '.join(killing)} fire K3")
    if undecided:
        return RuleResult(
            Rule.K3, Verdict.NOT_MEASURED, f"sides {', '.join(undecided)} have no 1M probe"
        )
    return RuleResult(Rule.K3, Verdict.PASS, f"{len(sides)} sides checked")


@dataclass(frozen=True)
class StepSpend:
    step: str
    cumulative: float


def spend_rule(spend: Sequence[StepSpend]) -> RuleResult:
    """Fires at $500 cumulative, or when a step ends above its cumulative cap."""
    if not spend:
        return RuleResult(Rule.K4, Verdict.NOT_MEASURED, "no spend file")
    unknown = [entry.step for entry in spend if entry.step not in STEP_CAPS]
    if unknown:
        raise ValueError(f"step {unknown[0]!r} is not one of {', '.join(STEP_CAPS)}")
    over = [entry for entry in spend if entry.cumulative > STEP_CAPS[entry.step]]
    total = max(entry.cumulative for entry in spend)
    if total >= KILL.hard_stop_dollars:
        return RuleResult(
            Rule.K4, Verdict.KILL, f"cumulative spend ${total:.2f} reached the hard stop"
        )
    if over:
        first = over[0]
        return RuleResult(
            Rule.K4,
            Verdict.KILL,
            f"step {first.step} ended at ${first.cumulative:.2f}, cap ${STEP_CAPS[first.step]:.0f}",
        )
    return RuleResult(
        Rule.K4, Verdict.PASS, f"cumulative spend ${total:.2f}, every step within its cap"
    )


@dataclass(frozen=True)
class FaultCounts:
    decisions: int
    refusals: int
    oracle_faults: int

    def __add__(self, other: "FaultCounts") -> "FaultCounts":
        return FaultCounts(
            self.decisions + other.decisions,
            self.refusals + other.refusals,
            self.oracle_faults + other.oracle_faults,
        )


def safety_rule(tests: Mapping[str, bool], faults: FaultCounts) -> RuleResult:
    """Fires when a leak, parity or oracle test fails, or when refusals plus oracle faults
    exceed 1 per 10,000 decisions."""
    failed = sorted(name for name, passed in tests.items() if not passed)
    if failed:
        return RuleResult(Rule.K5, Verdict.KILL, f"tests failed: {', '.join(failed)}")
    if faults.decisions == 0:
        return RuleResult(Rule.K5, Verdict.NOT_MEASURED, "no decisions counted")
    events = faults.refusals + faults.oracle_faults
    per = KILL.decisions_per_fault
    detail = (
        f"{events} refusals and oracle faults in {faults.decisions} decisions, "
        f"{events * per / faults.decisions:.3f} per {per:,}"
    )
    if events * per > faults.decisions:
        return RuleResult(Rule.K5, Verdict.KILL, detail)
    if not tests:
        return RuleResult(Rule.K5, Verdict.NOT_MEASURED, f"no test results; {detail}")
    return RuleResult(Rule.K5, Verdict.PASS, detail)
