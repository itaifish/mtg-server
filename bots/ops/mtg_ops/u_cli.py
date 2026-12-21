"""`u.py`: compute `U`, dollars per million self-play games, and write `u.json`.

The actor side comes from `--actor-bench` (the Step 2 `bench-env` output) or from `--shards`
(trajectory shards downloaded from a training step, counted against that step's actor hours).
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Callable, Sequence
from pathlib import Path
from types import MappingProxyType
from typing import Final

from mtg_eval.report.kill_rules import KILL

from mtg_ops.replicates import replicate_plan
from mtg_ops.steps import LEARNER
from mtg_ops.units import (
    UnitOptions,
    actor_counts_from_bench,
    actor_counts_from_shards,
    gpu_instance_type,
    observed_dollars_per_million,
    u_json,
    unit_costs,
)
from mtg_ops.usage import Usage

COMPILE_CHOICES: Final = MappingProxyType({"on": True, "off": False})
COMPILE_NAMES: Final = MappingProxyType({value: name for name, value in COMPILE_CHOICES.items()})


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="u.py", description=__doc__)
    root.add_argument("--learner-bench", type=Path, required=True, help="<gpu>-learner.json")
    root.add_argument("--infer-bench", type=Path, required=True, help="<gpu>-infer.json")
    actors = root.add_mutually_exclusive_group(required=True)
    actors.add_argument("--actor-bench", type=Path, help="c8g.4xlarge-env.json")
    actors.add_argument("--shards", type=Path, nargs="+", help="shard files or directories")
    root.add_argument("--usage", type=Path, required=True, help="the step's usage.json")
    root.add_argument("--out", type=Path, required=True, help="where to write u.json")
    root.add_argument(
        "--compile",
        choices=tuple(COMPILE_CHOICES),
        default=COMPILE_NAMES[LEARNER.compile],
        help="the learner rows to take T from; training runs with the default",
    )
    root.add_argument(
        "--gpu-price",
        type=float,
        help="the GPU price per hour before the Spot margin, such as its current Spot price, "
        "in place of the price in the usage file",
    )
    return root


def main(argv: Sequence[str] | None = None, printer: Callable[[str], None] = print) -> int:
    args = parser().parse_args(argv)
    usage = Usage.load(args.usage)
    actors = (
        actor_counts_from_bench(args.actor_bench)
        if args.actor_bench is not None
        else actor_counts_from_shards(list(args.shards), usage)
    )
    options = UnitOptions(COMPILE_CHOICES[args.compile], args.gpu_price)
    costs = unit_costs(args.learner_bench, args.infer_bench, actors, usage, options)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(u_json(costs))
    dollars = costs.dollars_per_million_games()
    gpu = gpu_instance_type(args.learner_bench, args.infer_bench)
    printer(f"actors: {actors.games} games, {actors.decisions} decisions from {actors.source}")
    printer(
        f"d {costs.decisions:.1f}, T {costs.trained:.0f}/s, I {costs.inferred:.0f}/s, "
        f"g_core {costs.core_games:.3f}/s, {gpu} ${costs.gpu_price:.4f}/h, "
        f"core ${costs.core_price:.5f}/h"
    )
    verdict = "above" if dollars > KILL.max_unit_cost else "at or below"
    printer(
        f"U = ${dollars:.2f} per million games, {verdict} the K1 limit of ${KILL.max_unit_cost:.0f}"
    )
    plan = replicate_plan(dollars)
    printer("replicate plan: " + ("none, K1 stops the run" if plan is None else plan.describe()))
    if args.shards is not None:
        observed = observed_dollars_per_million(actors, usage)
        printer(f"observed: ${observed:.2f} per million games from every instance-hour in usage")
    printer(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
