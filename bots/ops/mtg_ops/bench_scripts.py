"""The Step 2 benchmark scripts that Run Command runs on each host.

The run parameter stays idle during Step 2, so no workload unit starts, and each script runs its
benchmarks as one-off containers. Run Command keeps only the first 24,000 characters of a
command's output and the first 8,000 of its errors, so the benchmark writes everything to a log
file on the host. The script then uploads the log and the output files to
`s3://<bucket>/bench/<run id>/<yyyy-MM-dd>/<instance type>/`, prints the end of the log, and
exits with the benchmark's status. `run.py` downloads every file under that prefix. Each output
file carries `instance_type`, the type the host launched as, because a group can launch any type
in its list. The files also stay on the host under `/var/lib/mtg-bots/bench/<yyyy-MM-dd>/` until
it terminates.
"""

from __future__ import annotations

from dataclasses import dataclass
from types import MappingProxyType
from typing import Final

from mtg_ops.host_ready import HOST_READY, wait_for_host_lines
from mtg_ops.stack import FLEETS, STACK, Fleet, Repository
from mtg_ops.steps import PATHS

CONTAINER_UID: Final = 10001
INSTANCE_TYPE_KEY: Final = "instance_type"
BENCH_PREFIX: Final = "bench"
BODY_END: Final = "MTG_BENCH_BODY"


@dataclass(frozen=True)
class _BenchSettings:
    # `bench-env --seconds` is per seat-cell: four cells of 450 seconds are the spec's 30 minutes.
    env_seconds_per_cell: int = 450
    env_cells: int = 4
    # A bench-env thread stops at its deadline in the middle of a game, so a cell overruns its
    # seconds by one action at most. With these arguments on the Cloud Desktop the four cells
    # took 2,025 seconds, about 56 seconds over each cell's 450.
    env_action_allowance_seconds: int = 120
    # The cpu image pull, the ECR login and the uploads.
    actor_setup_allowance_seconds: int = 300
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
    actor_timeout_seconds: int = 3600
    # The clone (about 9 minutes on 4 vCPU), four learner cases and three inference batches of
    # 5 minutes each, the short clone and the image pulls come to about 52 minutes.
    gpu_timeout_seconds: int = 5400
    # The end of the log a script prints, under the 8,000 characters Run Command keeps.
    printed_log_bytes: int = 7000


BENCH: Final = _BenchSettings()


def actor_expected_seconds() -> int:
    """How long the actor script takes at most when nothing fails, with the longest wait for the
    host to boot."""
    per_cell = BENCH.env_seconds_per_cell + BENCH.env_action_allowance_seconds
    setup = HOST_READY.timeout_seconds + BENCH.actor_setup_allowance_seconds
    return setup + BENCH.env_cells * per_cell


def bench_prefix(day: str, instance_type: str) -> str:
    """The S3 prefix one host uploads its benchmark files to, ending in `/`."""
    return f"{BENCH_PREFIX}/{BENCH.run_id}/{day}/{instance_type}/"


def log_output(instance_type: str) -> str:
    return f"{instance_type}-bench.log"


def env_output(instance_type: str) -> str:
    return f"{instance_type}-env.json"


def learner_output(instance_type: str) -> str:
    return f"{instance_type}-learner.json"


def infer_output(instance_type: str) -> str:
    return f"{instance_type}-infer.json"


def _out_dir(day: str) -> str:
    return f"{STACK.data_dir}/bench/{day}"


def _header(day: str, image_tag: str) -> list[str]:
    return [
        "set -euo pipefail",
        *wait_for_host_lines(),
        f"registry={STACK.registry}",
        f"tag={image_tag}",
        f"data={STACK.data_dir}",
        f"out={_out_dir(day)}",
        f"aws ecr get-login-password --region {STACK.region} |"
        ' docker login --username AWS --password-stdin "$registry" >/dev/null',
        'run() { docker run --rm --network host -v "$data:$data" "$@"; }',
    ]


def _stamp(name: str, instance: str) -> str:
    return (
        f"jq --arg type {instance} '. + {{{INSTANCE_TYPE_KEY}: $type}}' \"$out/{name}\""
        f' > "$out/{name}.stamped" && mv "$out/{name}.stamped" "$out/{name}"'
    )


def _wrap(body: list[str], instance: str, day: str, names: tuple[str, ...]) -> str:
    """Runs `body` as a separate bash process with its output in the log, so that its
    `set -e` holds, then uploads the log and whichever outputs exist."""
    log = log_output(instance)
    destination = f"s3://{STACK.bucket}/{bench_prefix(day, instance)}"
    files = " ".join((*names, log))
    lines = [
        "set -uo pipefail",
        f"out={_out_dir(day)}",
        f'install -d -o {CONTAINER_UID} -g {CONTAINER_UID} "{STACK.data_dir}" "$out"',
        f'log="$out/{log}"',
        'body="$(mktemp)"',
        f"cat > \"$body\" <<'{BODY_END}'",
        *body,
        BODY_END,
        'bash "$body" > "$log" 2>&1',
        "status=$?",
        f"for name in {files}; do",
        '  if [ -f "$out/$name" ]; then',
        f'    aws s3 cp --only-show-errors --region {STACK.region} "$out/$name"'
        f' "{destination}$name" || status=1',
        "  fi",
        "done",
        f'tail -c {BENCH.printed_log_bytes} "$log" >&2',
        'exit "$status"',
    ]
    return "\n".join(lines)


def _actor_script(instance: str, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    names = (env_output(instance),)
    body = [
        *_header(day, image_tag),
        f'run "$registry/{Repository.CPU}:$tag" bench-env'
        f" --seconds {BENCH.env_seconds_per_cell} --threads {STACK.actor_processes_per_host}"
        f' --out "$out/{names[0]}"',
        _stamp(names[0], instance),
    ]
    return _wrap(body, instance, day, names), names


def _gpu_script(instance: str, day: str, image_tag: str) -> tuple[str, tuple[str, ...]]:
    learner, infer = learner_output(instance), infer_output(instance)
    names = (learner, infer)
    batches = " ".join(f"--batch {batch}" for batch in BENCH.infer_batches)
    run_dir = f"$work/runs/{BENCH.run_id}"
    body = [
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
        # The cases with `torch.compile` off run first and must pass. A case with it on that
        # fails to compile is recorded in the file with its traceback.
        f'run --gpus all "$registry/{Repository.LEARNER}:$tag" bench --instance {instance}'
        f' --shards "{run_dir}/shards" --seconds {BENCH.learner_seconds_per_case}'
        f' --compile-settings off on --out-dir "$out/{instance}-learner"',
        f'find "$out/{instance}-learner" -name {instance}.json -exec cp {{}} "$out/{learner}" \\;',
        _stamp(learner, instance),
        # bench-infer times a checkpoint's network, so a short clone of the same games makes one.
        f'run --gpus all "$registry/{Repository.LEARNER}:$tag" bc --run-id {BENCH.run_id}'
        f' --data-dir "$work" --idle-seconds {BENCH.clone_idle_seconds}'
        f" --parity-binary {PATHS.mtg_bot}",
        f'checkpoint="{run_dir}/checkpoints/$(jq -r .checkpoint_id'
        f' "{run_dir}/checkpoints/latest.json")"',
        f'run --gpus all "$registry/{Repository.GPU}:$tag" bench-infer --checkpoint "$checkpoint"'
        f" --device cuda {batches} --seconds {BENCH.infer_seconds_per_batch}"
        f' --out "$out/{infer}"',
        _stamp(infer, instance),
    ]
    return _wrap(body, instance, day, names), names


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
    the output files it uploads besides its log."""
    if instance_type not in FLEETS[fleet].instance_types:
        raise ValueError(f"{fleet} does not launch {instance_type}")
    if fleet is Fleet.ACTORS:
        return _actor_script(instance_type, day, image_tag)
    return _gpu_script(instance_type, day, image_tag)
