from pathlib import Path

import pytest

from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.ledger import Ledger
from mtg_ops.stack import STACK, Fleet
from mtg_ops.steps import GAME_ROWS, PPO, PROBES, STEPS, StepId, Tag
from tests.fakes import FakeClock, FakeCloud, pointer

TAG = "abc1234"
RUN_IDS = ("exp1-bc", "exp1-ppo")
SPEND = 0.0
MAX_UNREAD = "--max-unread-rows"
EXPECTED_ROWS = "--expected-game-rows"


def tag_key(run_id: str, tag: Tag) -> str:
    return f"runs/{run_id}/checkpoints/tags/{tag.value}.json"


def ignore(_: str) -> None:
    return None


def started(tmp_path: Path, step: StepId, probe: str | None) -> FakeCloud:
    objects = {
        tag_key(run_id, tag): pointer(f"{run_id}-u00000042") for run_id in RUN_IDS for tag in Tag
    }
    cloud = FakeCloud(spend=SPEND, objects=objects)
    controller = Controller(cloud, Ledger(tmp_path), FakeClock(), ignore)
    request = StartRequest(step, TAG, True, probe, SPEND)
    assert controller.start(request) is Exit.OK
    return cloud


def flag(args: tuple[str, ...], name: str) -> str:
    assert args.count(name) == 1, f"{name} appears {args.count(name)} times in {args}"
    return args[args.index(name) + 1]


def actors(step: StepId) -> int:
    return STEPS[step].fleets[Fleet.ACTORS] * STACK.actor_processes_per_host


THROTTLED = [
    pytest.param(StepId.PPO_1M, None, GAME_ROWS.selfplay, id="ppo-1m"),
    pytest.param(StepId.PPO_2M, None, GAME_ROWS.selfplay, id="ppo-2m"),
    *(pytest.param(StepId.PROBES, probe.name, GAME_ROWS.probe, id=probe.name) for probe in PROBES),
]


@pytest.mark.parametrize(("step", "probe", "rows"), THROTTLED)
def test_every_self_play_and_probe_actor_waits_for_the_learner(
    tmp_path: Path, step: StepId, probe: str | None, rows: int
) -> None:
    run = started(tmp_path, step, probe).run
    assert flag(run.actor_args, MAX_UNREAD) == str(2 * PPO.update_batch // actors(step))
    assert flag(run.actor_args, EXPECTED_ROWS) == str(rows)
    assert flag(run.learner_args, "--set") == f"ppo.update_batch={PPO.update_batch}"


def test_the_limit_at_the_experiment_fleet_is_two_batches_across_32_actors() -> None:
    assert actors(StepId.PPO_1M) == 32
    assert 2 * PPO.update_batch // actors(StepId.PPO_1M) == 8192


def test_behavior_cloning_actors_are_not_throttled(tmp_path: Path) -> None:
    run = started(tmp_path, StepId.CLONE, None).run
    assert MAX_UNREAD not in run.actor_args
    assert EXPECTED_ROWS not in run.actor_args
