"""The measured units behind `U` (spec section 1), from the Step 2 output and a step's usage.

- `T` is the best trained decisions per second in the learner benchmark.
- `I` is the best inferred decisions per second in the inference benchmark.
- `d` is the policy decisions per seat per game the actors recorded.
- `g_core` is games per second per Graviton core. Games counted in shards are divided by the
  actor instance-hours in `usage.json`. From `bench-env` it is the report's `g_core`, which
  weights the seat-cells equally as the training steps draw them, rather than by how many games
  each cell finished.
- Prices are the hour-weighted price each instance ran at in `usage.json`, times the 1.1 Spot
  margin. `core_price` is the actor instance price divided by its vCPUs.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final

from mtg_eval.report.shards import SeatKey, count_shards
from mtg_eval.report.unit_cost import UnitCosts
from mtg_eval.scores import Seat

from mtg_ops.stack import FLEETS, Fleet
from mtg_ops.usage import SECONDS_PER_HOUR, Usage


@dataclass(frozen=True)
class _UnitConstants:
    spot_margin: float = 1.1
    seats: int = 2
    games_per_million: float = 1e6


UNITS: Final = _UnitConstants()


@dataclass(frozen=True)
class ActorCounts:
    """Games and policy decisions over a measured number of core-seconds."""

    games: int
    decisions: int
    core_seconds: float
    source: str


def _load(path: Path) -> Any:  # noqa: ANN401
    return json.loads(path.read_text())


def best_rate(path: Path) -> float:
    """The highest `decisions_per_second` across a benchmark's rows."""
    rows = _load(path)["rows"]
    if not rows:
        raise ValueError(f"{path} has no benchmark rows")
    return max(float(row["decisions_per_second"]) for row in rows)


def actor_counts_from_bench(path: Path) -> ActorCounts:
    """Counts from a `mtg-bot bench-env` report. Its `decisions_per_seat` are means per game, and
    the core-seconds are set so that games over core-seconds is the report's `g_core`."""
    raw = _load(path)
    cells = raw["cells"]
    games = sum(int(cell["games"]) for cell in cells)
    decisions = round(
        sum(int(cell["games"]) * sum(map(float, cell["decisions_per_seat"])) for cell in cells)
    )
    g_core = float(raw["g_core"])
    if g_core <= 0:
        raise ValueError(f"{path} reports no games per core-second")
    return ActorCounts(games, decisions, games / g_core, f"bench-env {path}")


def actor_counts_from_shards(roots: list[Path], usage: Usage) -> ActorCounts:
    """A game is counted once per seat-cell from whichever seat has more episodes, since a seat
    whose decisions were all forced writes no episode."""
    counts = count_shards(roots)
    cells = {key.cell for key in counts.episodes}
    games = sum(max(counts.episodes.get(SeatKey(cell, seat), 0) for seat in Seat) for cell in cells)
    actors = FLEETS[Fleet.ACTORS]
    core_seconds = usage.hours_of(actors.instance_type) * actors.vcpus * SECONDS_PER_HOUR
    return ActorCounts(games, counts.decisions, core_seconds, f"{counts.shards} shards")


def unit_costs(learner: Path, infer: Path, actors: ActorCounts, usage: Usage) -> UnitCosts:
    if actors.games == 0 or actors.core_seconds <= 0:
        raise ValueError(f"{actors.source} counted no games or no actor time")
    actor = FLEETS[Fleet.ACTORS]
    return UnitCosts(
        decisions=actors.decisions / (UNITS.seats * actors.games),
        trained=best_rate(learner),
        inferred=best_rate(infer),
        core_games=actors.games / actors.core_seconds,
        gpu_price=usage.mean_price(FLEETS[Fleet.GPU].instance_type) * UNITS.spot_margin,
        core_price=usage.mean_price(actor.instance_type) * UNITS.spot_margin / actor.vcpus,
    )


def observed_dollars_per_million(actors: ActorCounts, usage: Usage) -> float:
    """Every instance-hour in the usage, priced with the margin, over the games counted."""
    return UNITS.games_per_million * usage.dollars() * UNITS.spot_margin / actors.games


def u_json(costs: UnitCosts) -> str:
    """The FORMATS.md `u.json` object."""
    return json.dumps(
        {
            "decisions": costs.decisions,
            "trained": costs.trained,
            "inferred": costs.inferred,
            "core_games": costs.core_games,
            "gpu_price": costs.gpu_price,
            "core_price": costs.core_price,
        },
        indent=2,
    )
