"""`mtg-toy check`: one toy-gate stage's checks and rates from its logs and shards.

It prints a JSON summary and exits 1 when any check fails.
"""

from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Final

from mtg_toy.checks import Check, actor_checks, learner_checks, partial_files
from mtg_toy.emf import Record, final, mean, read_records

ACTOR_RATES: Final = ("GamesPerSecond", "DecisionsPerSecond", "InferenceLatencyP99")
LEARNER_RATES: Final = ("TrainedDecisionsPerSecond",)
LEARNER_GAUGES: Final = ("Games", "PolicyVersion", "EpisodesAccepted", "DecisionsAccepted")
FAILED: Final = 1


@dataclass(frozen=True)
class Limits:
    # The spec's cloning map must reach 99% of bot decisions. One unmapped decision drops its
    # whole game, so a game share is a looser, upper-bound view of the same rule.
    bc_drop: float = 0.05
    # The spec drops an episode that lags more than 8 updates. On one CPU the learner is slow
    # next to the actors, so some lag is expected; more than this share starves the update.
    stale: float = 0.5


LIMITS: Final = Limits()


def _rates(records: Sequence[Record], names: Sequence[str]) -> dict[str, float | None]:
    return {name: mean(records, name) for name in names}


def summarize(
    actor_logs: Sequence[Path], learner_logs: Sequence[Path], shards: Path | None, limits: Limits
) -> dict[str, object]:
    checks: list[Check] = []
    summary: dict[str, object] = {}
    if actor_logs:
        actors = read_records(actor_logs)
        checks += actor_checks(actors, limits.bc_drop)
        summary["actor"] = _rates(actors, ACTOR_RATES)
    if learner_logs:
        finals = [final(read_records([path])) for path in learner_logs]
        checks += learner_checks(finals, limits.stale)
        everything = read_records(learner_logs)
        summary["learner"] = _rates(everything, LEARNER_RATES) | {
            name: final(everything).get(name) for name in LEARNER_GAUGES
        }
    if shards is not None:
        checks.append(partial_files(shards))
    summary["checks"] = [check.to_dict() for check in checks]
    summary["passed"] = all(check.passed for check in checks)
    return summary


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="mtg-toy")
    commands = root.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check", help="one stage's checks and rates")
    check.add_argument("--actor-log", type=Path, nargs="*", default=[])
    check.add_argument("--learner-log", type=Path, nargs="*", default=[])
    check.add_argument("--shards", type=Path)
    check.add_argument("--bc-drop-limit", type=float, default=LIMITS.bc_drop)
    check.add_argument("--stale-limit", type=float, default=LIMITS.stale)
    check.add_argument("--out", type=Path)
    return root


def main(argv: Sequence[str] | None = None) -> int:
    args = parser().parse_args(argv)
    summary = summarize(
        args.actor_log,
        args.learner_log,
        args.shards,
        Limits(bc_drop=args.bc_drop_limit, stale=args.stale_limit),
    )
    text = json.dumps(summary, indent=2)
    if args.out is not None:
        args.out.write_text(text)
    print(text)
    return 0 if summary["passed"] else FAILED


if __name__ == "__main__":
    sys.exit(main())
