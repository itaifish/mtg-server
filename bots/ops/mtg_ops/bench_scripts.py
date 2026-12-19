"""The Step 2 benchmark scripts that Run Command runs on each host.

The run parameter stays idle during Step 2, so no workload unit starts, and each script runs its
benchmarks as one-off containers. A script ends by printing one JSON line per output file,
`{"file": <name>, "content": <the file's JSON>}`, which `run.py` reads back from the command
output and saves under the state directory. The files also stay on the host under
`/var/lib/mtg-bots/bench/<yyyy-MM-dd>/` until it terminates.
"""

from __future__ import annotations

from dataclasses import dataclass
from types import MappingProxyType
from typing import Final

from mtg_ops.stack import FLEETS, STACK, Fleet, Repository

CONTAINER_UID: Final = 10001


@dataclass(frozen=True)
class _BenchSettings:
    actor_seconds: int = 1800
    learner_seconds_per_case: int = 300
    infer_seconds_per_batch: int = 300
    infer_batches: tuple[int, ...] = (64, 256, 1024)
    clone_games: int = 2000
    run_id: str = "exp1-bench"
    actor_timeout_seconds: int = 2700
    gpu_timeout_seconds: int = 3600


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


def _print_outputs(names: tuple[str, ...]) -> list[str]:
    return [
        f"jq -c --arg file {name} '{{file: $file, content: .}}' \"$out/{name}\"" for name in names
    ]


def _actor_script(day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    instance = FLEETS[Fleet.ACTORS].instance_type
    names = (env_output(instance),)
    lines = [
        *_header(day, image_tag),
        f'run "$registry/{Repository.CPU}:$tag" bench-env'
        f" --seconds {BENCH.actor_seconds} --processes {STACK.actor_processes_per_host}"
        f' --out "$out/{names[0]}"',
        *_print_outputs(names),
    ]
    return "\n".join(lines), names


def _gpu_script(fleet: Fleet, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    instance = FLEETS[fleet].instance_type
    learner, infer = learner_output(instance), infer_output(instance)
    batches = " ".join(f"--batch {batch}" for batch in BENCH.infer_batches)
    lines = [
        *_header(day, image_tag),
        f'shards="$out/{instance}-shards"',
        f'run --entrypoint /usr/local/bin/mtg-bot "$registry/{Repository.LEARNER}:$tag" actor'
        f" --run-id {BENCH.run_id} --policy purposeful --games {BENCH.clone_games}"
        ' --shard-dir "$shards"',
        f'run --gpus all "$registry/{Repository.LEARNER}:$tag" bench --instance {instance}'
        f' --shards "$shards" --seconds {BENCH.learner_seconds_per_case}'
        f' --out-dir "$out/{instance}-learner"',
        f'find "$out/{instance}-learner" -name {instance}.json -exec cp {{}} "$out/{learner}" \\;',
        f'run --gpus all "$registry/{Repository.GPU}:$tag" bench-infer --device cuda {batches}'
        f' --seconds {BENCH.infer_seconds_per_batch} --out "$out/{infer}"',
        *_print_outputs((learner, infer)),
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


def bench_script(fleet: Fleet, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    """The script for one host, and the names of the files it prints back."""
    if fleet is Fleet.ACTORS:
        return _actor_script(day, image_tag)
    return _gpu_script(fleet, day, image_tag)
