"""`U`, dollars per million self-play games, GPU plus CPU (Experiment 1 spec, section 1)."""

from dataclasses import dataclass
from typing import Final


@dataclass(frozen=True)
class _CostConstants:
    games: float = 1e6
    seconds_per_hour: float = 3600.0
    seats: int = 2


COST: Final = _CostConstants()


@dataclass(frozen=True)
class UnitCosts:
    """Measured units. Prices are dollars per hour and already include the 1.1 Spot margin.

    `decisions` is `d`, policy decisions per seat per game. `trained` is `T` and `inferred` is
    `I`, decisions per second per L4. `core_games` is `g_core`, encoded games per second per
    Graviton core.
    """

    decisions: float
    trained: float
    inferred: float
    core_games: float
    gpu_price: float
    core_price: float

    def dollars_per_million_games(self) -> float:
        per_game = COST.seats * self.decisions
        gpu_seconds = per_game / self.trained + per_game / self.inferred
        gpu = gpu_seconds / COST.seconds_per_hour * self.gpu_price
        cpu = 1 / self.core_games / COST.seconds_per_hour * self.core_price
        return COST.games * (gpu + cpu)
