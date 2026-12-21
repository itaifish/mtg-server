"""The Step 2 benchmark scripts that Run Command runs on each host.

The run parameter stays idle during Step 2, so no workload unit starts, and each script runs its
benchmarks as one-off containers. A script ends by printing one JSON line per output file,
`{"file": <name>, "content": <the file's JSON>}`, which `run.py` reads back from the command
output and saves under the state directory. Each printed file carries `instance_type`, the type
the host launched as, because a group can launch any type in its list. The files also stay on
the host under `/var/lib/mtg-bots/bench/<yyyy-MM-dd>/` until it terminates.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from types import MappingProxyType
from typing import Final

from mtg_ops.stack import FLEETS, STACK, Fleet, Repository
from mtg_ops.steps import PATHS

CONTAINER_UID: Final = 10001
INSTANCE_TYPE_KEY: Final = "instance_type"
FILE_KEY: Final = "file"
CONTENT_KEY: Final = "content"


@dataclass(frozen=True)
class _BenchSettings:
    # `bench-env --seconds` is per seat-cell: four cells of 450 seconds are the spec's 30 minutes.
    env_seconds_per_cell: int = 450
    learner_seconds_per_case: int = 300
    infer_seconds_per_batch: int = 300
    infer_batches: tuple[int, ...] = (64, 256, 1024)
    # The learner bench samples rows with replacement, so it needs real padding, not volume. One
    # purposeful process plays about 0.35 games a second on the Cloud Desktop, so 2,000 games on
    # one process would take 95 minutes. The clone runs one process per vCPU instead.
    clone_games: int = 512
    run_id: str = "exp1-bench"
    actor_id: str = "bench"
    # `mtg-learner bc` stops this long after it has read the last shard.
    clone_idle_seconds: int = 120
    actor_timeout_seconds: int = 2700
    # The clone (about 9 minutes on 4 vCPU), four learner cases and three inference batches of
    # 5 minutes each, the short clone and the image pulls come to about 52 minutes.
    gpu_timeout_seconds: int = 5400


BENCH: Final = _BenchSettings()


def env_output(instance_type: str) -> str:
    return f"{instance_type}-env.json"


def learner_output(instance_type: str) -> str:
    return f"{instance_type}-learner.json"


def infer_output(instance_type: str) -> str:
    return f"{instance_type}-infer.json"


def _header(day: str, image_tag: str) -> list[str]:
    return [
        "set -euo pipefail",
        f"registry={STACK.registry}",
        f"tag={image_tag}",
        f"data={STACK.data_dir}",
        f'out="$data/bench/{day}"',
        f"aws ecr get-login-password --region {STACK.region} |"
        ' docker login --username AWS --password-stdin "$registry" >/dev/null',
        f'install -d -o {CONTAINER_UID} -g {CONTAINER_UID} "$data" "$out"',
        'run() { docker run --rm --network host -v "$data:$data" "$@"; }',
    ]


def _print_outputs(names: tuple[str, ...], instance: str) -> list[str]:
    return [
        f"jq -c --arg file {name} --arg type {instance}"
        f" '{{{FILE_KEY}: $file, {CONTENT_KEY}: (. + {{{INSTANCE_TYPE_KEY}: $type}})}}'"
        f' "$out/{name}"'
        for name in names
    ]


def _actor_script(instance: str, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    names = (env_output(instance),)
    lines = [
        *_header(day, image_tag),
        f'run "$registry/{Repository.CPU}:$tag" bench-env'
        f" --seconds {BENCH.env_seconds_per_cell} --threads {STACK.actor_processes_per_host}"
        f' --out "$out/{names[0]}"',
        *_print_outputs(names, instance),
    ]
    return "\n".join(lines), names


def _gpu_script(instance: str, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    learner, infer = learner_output(instance), infer_output(instance)
    batches = " ".join(f"--batch {batch}" for batch in BENCH.infer_batches)
    run_dir = f"$work/runs/{BENCH.run_id}"
    lines = [
        *_header(day, image_tag),
        f'work="$out/{instance}-work"',
        "procs=$(nproc)",
        f"per_proc=$(( ({BENCH.clone_games} + procs - 1) / procs ))",
        "pids=()",
        'for i in $(seq 1 "$procs"); do',
        f'  run --entrypoint {PATHS.mtg_bot} "$registry/{Repository.LEARNER}:$tag" actor'
        f' --run-id {BENCH.run_id} --actor-id "{BENCH.actor_id}-$i" --policy purposeful'
        ' --max-games "$per_proc" --data-dir "$work" &',
        "  pids+=($!)",
        "done",
        'for pid in "${pids[@]}"; do wait "$pid"; done',
        f'run --gpus all "$registry/{Repository.LEARNER}:$tag" bench --instance {instance}'
        f' --shards "{run_dir}/shards" --seconds {BENCH.learner_seconds_per_case}'
        f' --out-dir "$out/{instance}-learner"',
        f'find "$out/{instance}-learner" -name {instance}.json -exec cp {{}} "$out/{learner}" \\;',
        # bench-infer times a checkpoint's network, so a short clone of the same games makes one.
        f'run --gpus all "$registry/{Repository.LEARNER}:$tag" bc --run-id {BENCH.run_id}'
        f' --data-dir "$work" --idle-seconds {BENCH.clone_idle_seconds}'
        f" --parity-binary {PATHS.mtg_bot}",
        f'checkpoint="{run_dir}/checkpoints/$(jq -r .checkpoint_id'
        f' "{run_dir}/checkpoints/latest.json")"',
        f'run --gpus all "$registry/{Repository.GPU}:$tag" bench-infer --checkpoint "$checkpoint"'
        f" --device cuda {batches} --seconds {BENCH.infer_seconds_per_batch}"
        f' --out "$out/{infer}"',
        *_print_outputs((learner, infer), instance),
    ]
    return "\n".join(lines), (learner, infer)


@dataclass(frozen=True)
class BenchHost:
    fleet: Fleet
    timeout_seconds: int


BENCH_HOSTS: Final = MappingProxyType(
    {
        Fleet.ACTORS: BenchHost(Fleet.ACTORS, BENCH.actor_timeout_seconds),
        Fleet.GPU: BenchHost(Fleet.GPU, BENCH.gpu_timeout_seconds),
        Fleet.BENCH_L40S: BenchHost(Fleet.BENCH_L40S, BENCH.gpu_timeout_seconds),
    }
)


def bench_script(
    fleet: Fleet, instance_type: str, day: str, image_tag: str
) -> tuple[str, tuple[str, ...]]:
    """The script for one host of the fleet that launched as `instance_type`, and the names of
    the files it prints back."""
    if instance_type not in FLEETS[fleet].instance_types:
        raise ValueError(f"{fleet} does not launch {instance_type}")
    if fleet is Fleet.ACTORS:
        return _actor_script(instance_type, day, image_tag)
    return _gpu_script(instance_type, day, image_tag)


def bench_entries(stdout: str) -> list[tuple[str, object]]:
    """The `(file name, content)` pairs a script printed. The containers also print JSON log
    lines to the same output, so a line counts only when it is an object with both keys."""
    entries: list[tuple[str, object]] = []
    for line in stdout.splitlines():
        if not line.startswith("{"):
            continue
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (
            isinstance(entry, dict)
            and isinstance(entry.get(FILE_KEY), str)
            and CONTENT_KEY in entry
        ):
            entries.append((entry[FILE_KEY], entry[CONTENT_KEY]))
    return entries
