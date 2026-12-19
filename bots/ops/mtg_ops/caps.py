"""The spend gate: a step starts only when the spend so far plus its expected cost stays under
both the $200 hard stop and the step's cumulative cap (kill rule K4)."""

from __future__ import annotations

from dataclasses import dataclass

from mtg_ops.steps import BUDGET, Step


@dataclass(frozen=True)
class CapCheck:
    spend: float
    expected: float
    cap: float
    cap_name: str

    @property
    def projected(self) -> float:
        return self.spend + self.expected

    @property
    def allowed(self) -> bool:
        return self.projected <= self.cap

    def describe(self) -> str:
        verdict = "within" if self.allowed else "over"
        return (
            f"spend ${self.spend:.2f} + expected ${self.expected:.2f} = "
            f"${self.projected:.2f}, {verdict} the {self.cap_name} of ${self.cap:.2f}"
        )


def check_caps(step: Step, spend: float, expected: float) -> CapCheck:
    """The tighter of the two caps decides, and the check names it."""
    if step.cumulative_cap < BUDGET.hard_cap:
        return CapCheck(spend, expected, step.cumulative_cap, f"step {step.id} cumulative cap")
    return CapCheck(spend, expected, BUDGET.hard_cap, "hard stop")
