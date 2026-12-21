"""The main-training replicate plan that the measured `U` picks (UNDER-2K-CONFIG.md, "U bands").

- `U` at or below $20: 3 replicates of 20M self-play games, as planned.
- Above $20 up to $27: 2 replicates of 20M.
- Above $27 up to $42: 2 replicates of 10M.
- Above $42: kill rule K1 stops the experiment, so no plan applies.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Final

from mtg_eval.report.kill_rules import KILL


@dataclass(frozen=True)
class ReplicatePlan:
    band: str
    replicates: int
    games_per_replicate: int

    def describe(self) -> str:
        millions = self.games_per_replicate // 1_000_000
        return f"{self.band}: R = {self.replicates} x {millions}M games"


@dataclass(frozen=True)
class _Band:
    upper: float
    plan: ReplicatePlan


BANDS: Final = (
    _Band(20.0, ReplicatePlan("U <= $20", 3, 20_000_000)),
    _Band(27.0, ReplicatePlan("$20 < U <= $27", 2, 20_000_000)),
    _Band(KILL.max_unit_cost, ReplicatePlan("$27 < U <= $42", 2, 10_000_000)),
)

# U with Spot GPU prices and `torch.compile` on (`exp1-step2/u-spot-compile.json`, 2026-12-21):
# T 5,470 decisions a second on a g5.2xlarge at $0.6437 an hour Spot in us-east-2c.
MEASURED_U: Final = 22.74


def replicate_plan(u: float) -> ReplicatePlan | None:
    """The plan for a unit cost in dollars per million games, or None above the K1 limit."""
    return next((band.plan for band in BANDS if u <= band.upper), None)


MAIN_PLAN: Final = replicate_plan(MEASURED_U)
