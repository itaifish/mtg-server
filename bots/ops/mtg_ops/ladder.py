"""The pool Elo ladder that `run.py watch` plays during a training step.

Every 30 minutes of training by default, or every N learner updates when the schedule names N,
one actor host plays a small ladder over Run Command:

- The first ladder of a run plays its target against the random bot and the purposeful bot. Those
  games tie the run to the random bot's fixed rating of 500.
- Every later ladder plays its target against the previous ladder's target only, so each version
  gets its rating from the version before it. S3 keeps every checkpoint, and the inference
  service fetches one by id when the GPU host's disk no longer holds it.
- Every bundle plays each pairing in both seat orders on the bundle's game seed, on each of the
  run's four seat-cells, so the seat-swapped games share a seed.
- `mtg-bot eval` asks the GPU host's inference service for the checkpoint seats, and runs as
  `LADDER.processes` single-threaded containers of one core each. That is 3 of the 32 actor
  processes of a training step, so the actors keep at least 90% of the fleet's cores.
- A ladder does not start while an earlier ladder's containers run on the host. Each of the two
  checkpoints a later ladder plays holds one of the inference service's resident sessions, so two
  ladders at once leave the actors' past-pool games almost none.
- The containers stop at `LADDER.play_seconds`, before Run Command's timeout, and the script
  removes them when it exits for any reason. A container left running would hold its sessions and
  its name for the next ladder.
- The results go to `runs/<run>/ladder/<eval id>/`. `mtg-bot eval` writes game records and no
  shards, and the learner reads only `runs/<run>/shards/`, so no ladder game enters training.
"""

from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import dataclass
from datetime import datetime, timedelta
from types import MappingProxyType
from typing import Any, Final

from mtg_ops.bench_scripts import CONTAINER_UID
from mtg_ops.host_ready import wait_for_host_lines
from mtg_ops.stack import STACK, Repository
from mtg_ops.steps import CHECKPOINT_OPPONENT, PATHS, SEAT_CELLS


@dataclass(frozen=True)
class _LadderSettings:
    every_minutes: float = 30.0
    # The ladder's share of the actor processes a training step runs, at most.
    actor_share: float = 0.10
    # One `mtg-bot eval` process plays this many bundles in a ladder against the two anchor
    # opponents. A bundle plays each pairing once on each of the 4 cells, so 14 bundles against
    # two opponents are 224 games. `GAMES_PER_SECOND` gives how long they take.
    bundles_per_process: int = 14
    games_in_flight: int = 32
    timeout_seconds: int = 2700
    # The part of `timeout_seconds` kept for the uploads after the games stop.
    upload_seconds: int = 300
    # The exit status and message of a ladder that did not start because an earlier one runs.
    # 75 is EX_TEMPFAIL.
    busy_status: int = 75
    busy_message: str = "an earlier ladder still runs on this host"
    container_prefix: str = "mtg-bots-"
    bot_opponent: str = "bot"
    random_bot: str = "bot:random@1"
    purposeful_bot: str = "bot:purposeful@1"
    results_prefix: str = "results-"
    results_suffix: str = ".parquet"
    eval_prefix: str = "ladder-"


LADDER: Final = _LadderSettings()
# Games one ladder core plays a second, by the kind of opponent. A bot opponent runs in the
# process, so only the target's seat asks the inference service. A checkpoint opponent asks it
# too, which doubles the policy calls of a game, so it is taken as half the rate.
GAMES_PER_SECOND: Final = MappingProxyType({LADDER.bot_opponent: 0.5, CHECKPOINT_OPPONENT: 0.25})
OPPONENT_KIND_SEPARATOR: Final = ":"
# The first ladder of a run plays these. The fit pins the random bot's rating.
ANCHOR_OPPONENTS: Final = (LADDER.random_bot, LADDER.purposeful_bot)
# The status bash exits with on SIGTERM, 128 plus the signal number 15.
SIGTERM_STATUS: Final = 143


@dataclass(frozen=True)
class LadderSchedule:
    """When the next ladder is due: every `every_updates` learner updates when set, and every
    `every_minutes` of training otherwise."""

    every_updates: int | None = None
    every_minutes: float = LADDER.every_minutes

    def due(self, now: datetime, update: int, last_start: datetime, last_update: int) -> bool:
        if self.every_updates is not None:
            return update - last_update >= self.every_updates
        return now - last_start >= timedelta(minutes=self.every_minutes)


def checkpoint_label(checkpoint_id: str) -> str:
    """The player label `mtg-bot eval` reads and writes for a checkpoint."""
    return f"{CHECKPOINT_OPPONENT}:{checkpoint_id}"


def games_per_second(opponent: str) -> float:
    return GAMES_PER_SECOND[opponent.split(OPPONENT_KIND_SEPARATOR, 1)[0]]


def play_seconds() -> int:
    """How long the ladder containers may play before the script stops them."""
    return LADDER.timeout_seconds - LADDER.upload_seconds


def ladder_processes(actor_processes: int) -> int:
    """The `mtg-bot eval` containers a ladder may run beside `actor_processes` actors."""
    return max(1, int(actor_processes * LADDER.actor_share))


@dataclass(frozen=True)
class LadderPlan:
    eval_id: str
    target: str
    opponents: tuple[str, ...]
    processes: int
    bundles_per_process: int

    @property
    def bundles(self) -> int:
        return self.processes * self.bundles_per_process

    @property
    def games(self) -> int:
        """Every pairing in both seat orders, on every cell, in every bundle."""
        return self.bundles * len(SEAT_CELLS) * 2 * len(self.opponents)

    @property
    def expected_seconds(self) -> float:
        """How long one process takes to play its games at `GAMES_PER_SECOND`."""
        per_opponent = self.bundles_per_process * len(SEAT_CELLS) * 2
        return sum(per_opponent / games_per_second(opponent) for opponent in self.opponents)

    def container_names(self) -> tuple[str, ...]:
        return tuple(
            f"{LADDER.container_prefix}{self.eval_id}-{index}" for index in range(self.processes)
        )

    def results_names(self) -> tuple[str, ...]:
        return tuple(
            f"{LADDER.results_prefix}{index}{LADDER.results_suffix}"
            for index in range(self.processes)
        )

    def manifest(self, index: int) -> dict[str, Any]:
        """The `mtg-bot eval` manifest of process `index`. The checkpoint seats ask the inference
        service, so `checkpoints` only satisfies the manifest check."""
        target = checkpoint_label(self.target)
        pairings = [
            pairing
            for opponent in self.opponents
            for pairing in (
                {"play": target, "draw": opponent},
                {"play": opponent, "draw": target},
            )
        ]
        return {
            "eval_id": self.eval_id,
            "cells": list(SEAT_CELLS),
            "bundles": self.bundles_per_process,
            "first_bundle": index * self.bundles_per_process,
            "pairings": pairings,
            "checkpoints": ".",
            "output": self.results_names()[index],
        }


def ladder_plan(target: str, earlier: Sequence[str], actor_processes: int) -> LadderPlan:
    """`earlier` lists the targets of the run's earlier ladders, oldest first."""
    previous = [item for item in earlier if item != target]
    opponents = (checkpoint_label(previous[-1]),) if previous else ANCHOR_OPPONENTS
    return LadderPlan(
        eval_id=f"{LADDER.eval_prefix}{target}",
        target=target,
        opponents=opponents,
        processes=ladder_processes(actor_processes),
        bundles_per_process=bundles_per_process(len(opponents)),
    )


def bundles_per_process(opponents: int) -> int:
    """Bundles for each process, so that every ladder plays as many games as the first one.
    A ladder with fewer opponents plays more bundles in the same time."""
    return LADDER.bundles_per_process * len(ANCHOR_OPPONENTS) // opponents


def results_prefix(run_id: str, eval_id: str) -> str:
    prefix = f"{PATHS.s3_ladder(run_id)}{eval_id}/"
    if prefix.startswith(PATHS.s3_shards(run_id)):
        raise AssertionError(f"{prefix} is under the learner's shard prefix")
    return prefix


def ratings_key(run_id: str) -> str:
    return f"{PATHS.s3_ladder(run_id)}ratings.jsonl"


def ladder_eval_args(manifest: str, endpoint: str) -> tuple[str, ...]:
    """The `mtg-bot eval` command line of one ladder process."""
    return (
        "eval",
        "--manifest",
        manifest,
        "--endpoint",
        endpoint,
        "--games-in-flight",
        str(LADDER.games_in_flight),
    )


def ladder_script(run_id: str, plan: LadderPlan, image_tag: str) -> str:
    """The Run Command script that plays the plan on one actor host and uploads the results."""
    work = f"{STACK.data_dir}/ladder/{plan.eval_id}"
    destination = results_prefix(run_id, plan.eval_id)
    names = plan.container_names()
    running = f"docker ps -q --filter name={LADDER.container_prefix}{LADDER.eval_prefix}"
    lines = [
        "set -euo pipefail",
        *wait_for_host_lines(),
        f'if [ -n "$({running})" ]; then',
        f'  echo "{LADDER.busy_message}" >&2',
        f"  exit {LADDER.busy_status}",
        "fi",
        f"names=({' '.join(names)})",
        """trap 'docker rm -f "${names[@]}" > /dev/null 2>&1 || true' EXIT""",
        f"trap 'exit {SIGTERM_STATUS}' TERM",
        f"play_seconds=$(( {play_seconds()} - SECONDS ))",
        f'work="{work}"',
        f'install -d -o {CONTAINER_UID} -g {CONTAINER_UID} "$work"',
    ]
    for index in range(plan.processes):
        lines += [
            f"cat > \"$work/manifest-{index}.json\" <<'MTG_LADDER_MANIFEST'",
            json.dumps(plan.manifest(index)),
            "MTG_LADDER_MANIFEST",
        ]
    lines += [
        f'chown -R {CONTAINER_UID}:{CONTAINER_UID} "$work"',
        f'endpoint="$(aws ssm get-parameter --region {STACK.region} --name'
        f' {STACK.infer_parameter} --query Parameter.Value --output text)"',
        f"aws ecr get-login-password --region {STACK.region} |"
        f" docker login --username AWS --password-stdin {STACK.registry} >/dev/null",
        "pids=()",
        f"for index in $(seq 0 {plan.processes - 1}); do",
        '  timeout "$play_seconds" docker run --rm --name "${names[$index]}"'
        " --network host --cpus 1"
        f' -v "{STACK.data_dir}:{STACK.data_dir}"'
        f" {STACK.registry}/{Repository.CPU}:{image_tag} "
        + " ".join(ladder_eval_args('"$work/manifest-$index.json"', '"$endpoint"'))
        + " &",
        "  pids+=($!)",
        "done",
        "status=0",
        'for pid in "${pids[@]}"; do wait "$pid" || status=$?; done',
        'if [ "$status" -ne 0 ]; then exit "$status"; fi',
    ]
    for name in plan.results_names():
        lines.append(
            f"aws s3api put-object --region {STACK.region} --bucket {STACK.bucket}"
            f' --key {destination}{name} --body "$work/{name}"'
            f" --tagging {STACK.data_tag_key}={STACK.ladder_data_tag} >/dev/null"
        )
    lines.append('rm -rf "$work"')
    return "\n".join(lines)
