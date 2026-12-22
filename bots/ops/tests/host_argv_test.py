"""The command lines the host units start for every training run and for the ladder.

`tests/fixtures/host_argv.json` records them. `mtg-bot` (`src/cli/host_argv_test.rs`) and
`mtg-learner` (`tests/host_argv_test.py`) parse every command line in it, so a flag one side
passes and the other does not read fails a test. Run with `UPDATE_HOST_ARGV=1` to rewrite the
file after a deliberate change.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Final

from mtg_ops.control import training_run
from mtg_ops.gpu_memory import GPU_MEMORY_FLAG, TRAINING_GPU
from mtg_ops.ladder import ladder_eval_args
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import STACK
from mtg_ops.steps import PROBES, STEPS, StepId, Training, actor_processes, probe_training
from tests.host_scripts import HOST, Container, Host, dump

FIXTURE: Final = Path(__file__).parent / "fixtures" / "host_argv.json"
UPDATE_VAR: Final = "UPDATE_HOST_ARGV"
IMAGE_TAG: Final = "0123456789ab"
ACTOR_INDEX: Final = "1"
LADDER_MANIFEST: Final = f"{STACK.data_dir}/ladder/ladder-exp1-ppo-u00000300/manifest-0.json"

# The checkpoint a warm-started run restores, by the run it comes from.
WARM_CHECKPOINTS: Final = {"exp1-bc": "exp1-bc-u00000400", "exp1-ppo": "exp1-ppo-u00001500"}

TRAIN_STEPS: Final = (StepId.CLONE, StepId.PPO_1M, StepId.PPO_2M)


def _trainings() -> dict[str, Training]:
    trainings: dict[str, Training] = {}
    for step_id in TRAIN_STEPS:
        training = STEPS[step_id].training
        if training is None:
            raise AssertionError(f"step {step_id} has no training run")
        trainings[step_id.value] = training
    for probe in PROBES:
        trainings[f"{StepId.PROBES.value}:{probe.name}"] = probe_training(probe)
    return trainings


def _run_config(training: Training) -> RunConfig:
    warm = None
    if training.warm_start is not None:
        warm = WARM_CHECKPOINTS[training.warm_start.run_id]
    actors = actor_processes(STEPS[StepId.CLONE].fleets)
    return training_run(training, actors, IMAGE_TAG, warm)


def _containers(root: Path, run: RunConfig) -> dict[str, Container]:
    host = Host(root, run)
    host.publish_endpoint()
    return {
        "learner": host.start("learner"),
        "infer": host.start("infer"),
        "actor": host.start("actor", ACTOR_INDEX),
    }


def _fixture(root: Path) -> dict[str, object]:
    runs = {
        name: {
            workload: container.to_dict()
            for workload, container in _containers(root / str(index), _run_config(training)).items()
        }
        for index, (name, training) in enumerate(_trainings().items())
    }
    endpoint = f"{HOST.private_ip}:{STACK.infer_port}"
    return {"runs": runs, "ladder": {"argv": list(ladder_eval_args(LADDER_MANIFEST, endpoint))}}


def test_the_recorded_command_lines_are_the_ones_the_hosts_start(tmp_path: Path) -> None:
    actual = dump(_fixture(tmp_path))
    if os.environ.get(UPDATE_VAR):
        FIXTURE.parent.mkdir(exist_ok=True)
        FIXTURE.write_text(actual)
    assert FIXTURE.read_text() == actual, f"stale {FIXTURE}; rerun with {UPDATE_VAR}=1"


def test_actors_reach_the_address_the_inference_service_binds(tmp_path: Path) -> None:
    containers = _containers(tmp_path, _run_config(_trainings()[StepId.PPO_1M.value]))
    infer = containers["infer"].argv
    bind = infer[infer.index("--bind") + 1]
    port = infer[infer.index("--port") + 1]
    assert containers["actor"].env["MTG_BOTS_INFER_ENDPOINT"] == f"{bind}:{port}"


def _flag(argv: list[str], flag: str) -> str:
    return argv[argv.index(flag) + 1]


def test_the_learner_and_the_inference_service_get_their_gpu_budgets() -> None:
    fixture = json.loads(FIXTURE.read_text())
    for name, workloads in fixture["runs"].items():
        learner = _flag(workloads["learner"]["argv"], GPU_MEMORY_FLAG)
        infer = _flag(workloads["infer"]["argv"], GPU_MEMORY_FLAG)
        assert int(learner) == TRAINING_GPU.learner_mib, name
        assert int(infer) == TRAINING_GPU.infer_mib, name


def test_every_workload_uses_the_directory_of_its_run() -> None:
    fixture = json.loads(FIXTURE.read_text())
    for name, workloads in fixture["runs"].items():
        run_id = workloads["learner"]["env"]["MTG_BOTS_RUN_ID"]
        infer = workloads["infer"]["argv"]
        checkpoints = infer[infer.index("--checkpoints") + 1]
        assert checkpoints == f"{STACK.data_dir}/runs/{run_id}/checkpoints", name
        assert workloads["actor"]["env"]["MTG_BOTS_RUN_ID"] == run_id, name


def test_a_warm_start_restores_the_checkpoint_the_learner_starts_from(tmp_path: Path) -> None:
    warm_started = {
        name: training for name, training in _trainings().items() if training.warm_start
    }
    assert warm_started
    for index, (name, training) in enumerate(warm_started.items()):
        run = _run_config(training)
        host = Host(tmp_path / str(index), run)
        copies = {(command[2], command[3]) for command in host.restore() if command[1] == "sync"}
        learner = run.learner_args
        init_from = learner[learner.index("--init-from") + 1]
        (restore,) = run.restore
        source = f"s3://{STACK.bucket}/runs/{restore.run_id}/checkpoints/{restore.checkpoint_id}"
        assert (source, init_from) in copies, name
