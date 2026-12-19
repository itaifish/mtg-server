"""`mtg-eval`: the report, uplift, pool Elo, sample-size planning and coverage checks."""

import argparse
import json
import sys
from collections.abc import Callable, Sequence
from dataclasses import asdict
from pathlib import Path
from types import MappingProxyType
from typing import Final

from mtg_eval.elo.ladder import LADDER, LadderOptions, RateScale, fit_ladder
from mtg_eval.intervals import clopper_pearson
from mtg_eval.intervals.fixed import FIXED, fixed_sample_size
from mtg_eval.intervals.normal_mixture import mixture_sample_size
from mtg_eval.intervals.null_simulation import ClusteredBundles, Simulation, null_coverage
from mtg_eval.intervals.stopping import STOP, StopRule
from mtg_eval.records import read_records
from mtg_eval.report.build import build_report
from mtg_eval.report.manifest import load_manifest
from mtg_eval.report.render import JSON_INDENT, write_report
from mtg_eval.uplift import uplift


def _print(value: object) -> None:
    sys.stdout.write(json.dumps(value, indent=JSON_INDENT) + "\n")


def _report(args: argparse.Namespace) -> None:
    report = build_report(load_manifest(args.manifest))
    write_report(report, args.out)
    _print([asdict(rule) for rule in report.rules])


def _uplift(args: argparse.Namespace) -> None:
    records = read_records(args.results)
    _print(
        [
            {
                "seat_cell": u.cell.label(),
                "both": asdict(u.both.points()),
                "play": asdict(u.play.points()),
                "draw": asdict(u.draw.points()),
            }
            for u in uplift(records, args.pilot, args.baseline)
        ]
    )


def _elo(args: argparse.Namespace) -> None:
    options = LadderOptions(RateScale(args.scale), args.resamples, seed=args.seed)
    ladder = fit_ladder(read_records(args.results), args.anchor, options)
    _print({player: asdict(rating) for player, rating in ladder.players.items()})


def _plan(args: argparse.Namespace) -> None:
    _print(
        {
            "fixed_bonferroni": fixed_sample_size(
                args.half_width, args.alpha, args.family, args.variance
            ),
            "normal_mixture": mixture_sample_size(
                args.half_width, args.alpha, args.family, args.variance
            ),
        }
    )


def _timeout_gate(args: argparse.Namespace) -> None:
    _print(
        {
            "upper_95": clopper_pearson.upper_bound(args.events, args.trials),
            "passes": clopper_pearson.passes(args.events, args.trials),
            "max_events_at_trials": clopper_pearson.max_events(args.trials),
            "min_trials_at_zero": clopper_pearson.min_trials_at_zero(),
        }
    )


def _coverage(args: argparse.Namespace) -> None:
    coverage = null_coverage(
        ClusteredBundles(args.rate),
        StopRule(args.alpha, args.half_width, args.inspect_every, args.planned_count),
        Simulation(args.max_bundles, args.repetitions, args.seed),
    )
    _print(
        asdict(coverage)
        | {"miss_upper_95": coverage.miss_upper_bound, "demonstrated": coverage.demonstrated}
    )


COMMANDS: Final[MappingProxyType[str, Callable[[argparse.Namespace], None]]] = MappingProxyType(
    {
        "report": _report,
        "uplift": _uplift,
        "elo": _elo,
        "plan": _plan,
        "timeout-gate": _timeout_gate,
        "coverage": _coverage,
    }
)


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="mtg-eval", description=__doc__)
    commands = root.add_subparsers(dest="command", required=True)

    report = commands.add_parser(
        "report", help="evaluate K1 to K5 and write report.md and report.json"
    )
    report.add_argument("--manifest", type=Path, required=True)
    report.add_argument("--out", type=Path, required=True)

    up = commands.add_parser("uplift", help="uplift per seat-cell in points")
    up.add_argument("--results", type=Path, nargs="+", required=True)
    up.add_argument("--pilot", required=True)
    up.add_argument("--baseline", required=True)

    elo = commands.add_parser("elo", help="pool Elo with bootstrap intervals")
    elo.add_argument("--results", type=Path, nargs="+", required=True)
    elo.add_argument("--anchor", required=True)
    elo.add_argument(
        "--scale", choices=[s.value for s in RateScale], default=RateScale.GAME_ONE.value
    )
    elo.add_argument("--resamples", type=int, default=LADDER.resamples)
    elo.add_argument("--seed", type=int, default=LADDER.seed)

    plan = commands.add_parser("plan", help="games per seat-cell for a simultaneous half-width")
    plan.add_argument("--half-width", type=float, required=True)
    plan.add_argument("--alpha", type=float, required=True)
    plan.add_argument("--family", type=int, default=1)
    plan.add_argument("--variance", type=float, default=FIXED.worst_case_variance)

    gate = commands.add_parser("timeout-gate", help="the exact 1% timeout gate")
    gate.add_argument("--events", type=int, required=True)
    gate.add_argument("--trials", type=int, required=True)

    cover = commands.add_parser("coverage", help="null simulation of the betting stop rule")
    cover.add_argument("--rate", type=float, required=True)
    cover.add_argument("--alpha", type=float, required=True)
    cover.add_argument("--half-width", type=float, required=True)
    cover.add_argument("--max-bundles", type=int, required=True)
    cover.add_argument("--repetitions", type=int, required=True)
    cover.add_argument("--inspect-every", type=int, default=STOP.inspect_every)
    cover.add_argument("--planned-count", type=int, default=None)
    cover.add_argument("--seed", type=int, default=LADDER.seed)
    return root


def main(argv: Sequence[str] | None = None) -> None:
    args = parser().parse_args(argv)
    COMMANDS[args.command](args)
