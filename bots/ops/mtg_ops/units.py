"""The measured units behind `U` (spec section 1), from the Step 2 output and a step's usage.

- `T` is the best trained decisions per second in the learner benchmark rows with the
  `torch.compile` setting training runs with, which is on (`mtg_ops.steps.LEARNER`).
- `I` is the best inferred decisions per second in the inference benchmark.
- `d` is the policy decisions per seat per game the actors recorded.
- `g_core` is games per second per Graviton core. Games counted in shards are divided by the
  actor instance-hours in `usage.json`. From `bench-env` it is the report's `g_core`, which
  weights the seat-cells equally as the training steps draw them, rather than by how many games
  each cell finished.
- Prices are the hour-weighted price each instance ran at in `usage.json`, times the 1.1 Spot
  margin. `gpu_price` is the price of the instance type the learner benchmark names, since the
  GPU group can launch any type in its list, or a given hourly price, such as the type's Spot
  price when the benchmark host ran On-Demand. `core_price` is the actor price per vCPU-hour.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Final

from mtg_eval.report.shards import count_shards
from mtg_eval.report.unit_cost import UnitCosts

from mtg_ops.bench_scripts import INSTANCE_TYPE_KEY
from mtg_ops.stack import FLEETS, Fleet
from mtg_ops.steps import LEARNER
from mtg_ops.usage import SECONDS_PER_HOUR, Usage


@dataclass(frozen=True)
class _UnitConstants:
    spot_margin: float = 1.1
    seats: int = 2
    games_per_million: float = 1e6
    compile_key: str = "compile"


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


def bench_instance_type(path: Path) -> str:
    """The instance type a benchmark file says it ran on."""
    raw = _load(path)
    if INSTANCE_TYPE_KEY not in raw:
        raise ValueError(f"{path} does not name the instance type it ran on")
    return str(raw[INSTANCE_TYPE_KEY])


def gpu_instance_type(learner: Path, infer: Path) -> str:
    """The type both GPU benchmarks ran on. Files from two hosts would price one with the other."""
    trained_on, inferred_on = bench_instance_type(learner), bench_instance_type(infer)
    if trained_on != inferred_on:
        raise ValueError(f"{learner} ran on {trained_on} but {infer} ran on {inferred_on}")
    return trained_on


def best_rate(path: Path) -> float:
    """The highest `decisions_per_second` across a benchmark's rows."""
    rows = _load(path)["rows"]
    if not rows:
        raise ValueError(f"{path} has no benchmark rows")
    return max(float(row["decisions_per_second"]) for row in rows)


@dataclass(frozen=True)
class UnitOptions:
    """`compiled` picks the learner rows with `torch.compile` on or off. `gpu_hourly` replaces
    the GPU price in `usage.json`, before the margin."""

    compiled: bool = LEARNER.compile
    gpu_hourly: float | None = None


def trained_rate(path: Path, compiled: bool = LEARNER.compile) -> float:
    """The highest `decisions_per_second` across the learner rows whose `torch.compile` setting
    is `compiled`."""
    rows = [row for row in _load(path)["rows"] if bool(row[UNITS.compile_key]) is compiled]
    if not rows:
        setting = "on" if compiled else "off"
        raise ValueError(f"{path} has no learner rows with torch.compile {setting}")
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
    """A game is one episode id, which both of its seats share, so a seat whose decisions were
    all forced and a list that is not a preset both count."""
    counts = count_shards(roots)
    games = counts.games
    core_seconds = usage.core_hours(FLEETS[Fleet.ACTORS].instance_types) * SECONDS_PER_HOUR
    return ActorCounts(games, counts.decisions, core_seconds, f"{counts.shards} shards")


def unit_costs(
    learner: Path,
    infer: Path,
    actors: ActorCounts,
    usage: Usage,
    options: UnitOptions | None = None,
) -> UnitCosts:
    if actors.games == 0 or actors.core_seconds <= 0:
        raise ValueError(f"{actors.source} counted no games or no actor time")
    chosen = UnitOptions() if options is None else options
    trained = trained_rate(learner, chosen.compiled)
    inferred = best_rate(infer)
    gpu_hourly = (
        usage.mean_price(gpu_instance_type(learner, infer))
        if chosen.gpu_hourly is None
        else chosen.gpu_hourly
    )
    return UnitCosts(
        decisions=actors.decisions / (UNITS.seats * actors.games),
        trained=trained,
        inferred=inferred,
        core_games=actors.games / actors.core_seconds,
        gpu_price=gpu_hourly * UNITS.spot_margin,
        core_price=usage.core_price(FLEETS[Fleet.ACTORS].instance_types) * UNITS.spot_margin,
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
