import json
from pathlib import Path

import pytest

from mtg_ops.cloud import CommandStatus
from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.gpu_memory import TRAINING_GPU, infer_flags
from mtg_ops.ledger import Active, Ledger
from mtg_ops.stack import FLEETS, Fleet, Repository
from mtg_ops.steps import PROBES, StepId
from tests.fakes import START, FakeClock, FakeCloud, bench_uploads, manifest, pointer

TAG = "abc1234"
BC_TAG_KEY = "runs/exp1-bc/checkpoints/tags/bc-final.json"
GPU = FLEETS[Fleet.GPU].asg_name
ACTORS = FLEETS[Fleet.ACTORS].asg_name
L40S = FLEETS[Fleet.BENCH_L40S].asg_name
BENCH_DAY = START.strftime("%Y-%m-%d")


def make(tmp_path: Path, cloud: FakeCloud) -> tuple[Controller, Ledger, list[str]]:
    lines: list[str] = []
    ledger = Ledger(tmp_path)
    return Controller(cloud, ledger, FakeClock(), lines.append), ledger, lines


def start(
    controller: Controller,
    step: StepId,
    yes: bool = True,
    probe: str | None = None,
    expected_cost: float | None = None,
) -> Exit:
    return controller.start(StartRequest(step, TAG, yes, probe, expected_cost))


def test_a_spending_step_needs_yes_and_prints_its_cost_first(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=10.0)
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE, yes=False) is Exit.NEEDS_YES
    assert lines[0].startswith("Step 3: Behavior cloning")
    assert "Expected cost $31.70" in lines[0]
    assert cloud.calls == []


def test_refuses_a_step_whose_expected_cost_passes_its_cumulative_cap(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=104.0)
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE) is Exit.REFUSED
    assert any("over the step 3 cumulative cap of $135.00" in line for line in lines)
    assert cloud.calls == []


def test_allows_a_step_that_lands_exactly_on_its_cap(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=103.3)
    controller, _, _ = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE) is Exit.OK


def test_the_expected_cost_override_counts_against_the_cap(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=10.0)
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE, expected_cost=130.0) is Exit.REFUSED
    assert "Expected cost $130.00" in lines[0]


def test_refuses_to_launch_a_tag_that_is_missing_from_a_repository(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=10.0, images={f"{Repository.CPU}:{TAG}", f"{Repository.GPU}:{TAG}"})
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE) is Exit.REFUSED
    assert lines[-1] == f"Missing images for tag {TAG}: {Repository.LEARNER}"
    assert cloud.calls == []


def test_refuses_to_launch_without_a_spend_datapoint(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=None)
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.BENCH) is Exit.REFUSED
    assert any("no datapoint" in line for line in lines)


def test_refuses_while_a_step_is_active_or_a_group_runs(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    controller, ledger, _ = make(tmp_path, cloud)
    ledger.set_active(Active(StepId.CLONE, START))
    assert start(controller, StepId.PPO_1M) is Exit.REFUSED
    ledger.clear_active()
    cloud.desired[ACTORS] = 1
    assert start(controller, StepId.PPO_1M) is Exit.REFUSED
    assert cloud.calls == []


def test_training_writes_the_run_before_it_scales(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    controller, ledger, _ = make(tmp_path, cloud)
    assert start(controller, StepId.CLONE) is Exit.OK
    assert cloud.calls[0] == "put_run exp1-bc"
    assert f"set_desired {GPU} 1" in cloud.calls
    assert f"set_desired {ACTORS} 2" in cloud.calls
    assert cloud.run.learner_args[:2] == ("bc", "--parity-binary")
    assert cloud.run.learner_args[-2:] == ("--target-games", "1000000")
    assert cloud.run.infer_args == (
        "--checkpoints",
        "/var/lib/mtg-bots/runs/exp1-bc/checkpoints",
        *infer_flags(TRAINING_GPU),
    )
    active = ledger.active()
    assert active is not None and active.step is StepId.CLONE


def test_ppo_warm_starts_from_bc_final_and_restores_it(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=40.0, objects={BC_TAG_KEY: pointer("exp1-bc-u00000042")})
    controller, _, _ = make(tmp_path, cloud)
    assert start(controller, StepId.PPO_1M) is Exit.OK
    args = cloud.run.learner_args
    init = args[args.index("--init-from") + 1]
    assert init == "/var/lib/mtg-bots/runs/exp1-ppo/checkpoints/exp1-bc-u00000042"
    assert [(r.run_id, r.checkpoint_id) for r in cloud.run.restore] == [
        ("exp1-bc", "exp1-bc-u00000042")
    ]


def test_ppo_refuses_before_the_clone_has_tagged_bc_final(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=40.0)
    controller, ledger, _ = make(tmp_path, cloud)
    assert start(controller, StepId.PPO_1M) is Exit.REFUSED
    assert cloud.calls == []
    assert ledger.active() is None


def test_probe_step_needs_a_probe_and_plays_against_the_milestone(tmp_path: Path) -> None:
    key = "runs/exp1-ppo/checkpoints/tags/milestone-1M.json"
    cloud = FakeCloud(spend=90.0, objects={key: pointer("exp1-ppo-u00000500")})
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.PROBES) is Exit.REFUSED
    assert "needs --probe" in lines[-1]
    assert start(controller, StepId.PROBES, probe=PROBES[0].name) is Exit.OK
    actor = cloud.run.actor_args
    assert actor[actor.index("--probe-opponent") + 1] == "checkpoint:exp1-ppo-u00000500"
    cells = [actor[index + 1] for index, arg in enumerate(actor) if arg == "--cell"]
    assert cells == ["ruby-storm/esper-goryos", "esper-goryos/ruby-storm"]
    assert actor[actor.index("--probe-deck") + 1] == "ruby-storm"
    assert cloud.run.run_id == "exp1-probe-storm-1m"
    assert any("Expected cost $3.51" in line for line in lines)


def test_watch_finishes_the_step_at_its_target(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    controller, ledger, _ = make(tmp_path, cloud)
    start(controller, StepId.CLONE)
    cloud.objects["runs/exp1-bc/checkpoints/latest.json"] = pointer("exp1-bc-u00000009")
    cloud.objects["runs/exp1-bc/checkpoints/exp1-bc-u00000009/manifest.json"] = manifest(1_000_000)
    cloud.spend = 12.0
    assert controller.watch() is Exit.OK
    assert cloud.desired[GPU] == 0 and cloud.desired[ACTORS] == 0
    assert cloud.run.is_idle
    assert ledger.active() is None
    assert ledger.spend() == [{"step": "3", "cumulative": 12.0}]
    usage = json.loads(ledger.usage_path(StepId.CLONE, None).read_text())
    assert len(usage["instances"]) == 3


def test_watch_stops_everything_when_spend_reaches_the_cap(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    controller, _, _ = make(tmp_path, cloud)
    start(controller, StepId.CLONE)
    cloud.spend = 135.0
    assert controller.watch() is Exit.CAP_STOP
    assert all(count == 0 for count in cloud.desired.values())
    assert cloud.run.is_idle


def test_stop_scales_every_group_before_it_idles_the_run(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=3.0)
    controller, ledger, _ = make(tmp_path, cloud)
    start(controller, StepId.CLONE)
    cloud.calls.clear()
    assert controller.stop() is Exit.OK
    assert cloud.calls == [
        f"set_desired {GPU} 0",
        f"set_desired {L40S} 0",
        f"set_desired {ACTORS} 0",
        "put_run none",
        "delete_default_route rtb-private",
        "delete_nat_gateway nat-1",
        "release_address eipalloc-1",
    ]
    assert ledger.active() is None
    assert ledger.spend() == [{"step": "3", "cumulative": 3.0}]


def test_bench_runs_on_each_host_saves_the_output_and_scales_down(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=1.0)
    cloud.objects = {
        **bench_uploads(BENCH_DAY, "c8g.4xlarge", "c8g.4xlarge-env.json"),
        **bench_uploads(
            BENCH_DAY, "g6.2xlarge", "g6.2xlarge-learner.json", "g6.2xlarge-infer.json"
        ),
        **bench_uploads(
            BENCH_DAY, "g6e.xlarge", "g6e.xlarge-learner.json", "g6e.xlarge-infer.json"
        ),
    }
    controller, ledger, _ = make(tmp_path, cloud)
    assert start(controller, StepId.BENCH) is Exit.OK
    assert cloud.calls[0] == "put_run none"
    assert len(cloud.scripts) == 3
    saved = sorted(path.name for path in (tmp_path / "bench" / BENCH_DAY).iterdir())
    assert saved == [
        "c8g.4xlarge-bench.log",
        "c8g.4xlarge-env.json",
        "g6.2xlarge-bench.log",
        "g6.2xlarge-infer.json",
        "g6.2xlarge-learner.json",
        "g6e.xlarge-bench.log",
        "g6e.xlarge-infer.json",
        "g6e.xlarge-learner.json",
    ]
    assert all(count == 0 for count in cloud.desired.values())
    assert ledger.usage_path(StepId.BENCH, None).exists()
    assert ledger.active() is None


def test_bench_fails_but_still_scales_down_when_a_host_fails(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=1.0, command_status=CommandStatus.FAILED)
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.BENCH) is Exit.FAILED
    assert all(count == 0 for count in cloud.desired.values())
    assert any("no output for" in line for line in lines)


def test_verify_reports_missing_images_and_launches_nothing(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=None, images={f"{Repository.CPU}:{TAG}"})
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.DEPLOY, yes=False) is Exit.FAILED
    assert any("mtg-bot-gpu, mtg-learner" in line for line in lines)
    assert cloud.calls == []


def test_local_steps_start_nothing(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=None)
    controller, _, _ = make(tmp_path, cloud)
    assert start(controller, StepId.EVAL) is Exit.OK
    assert cloud.calls == []


def test_advance_finishes_the_active_step_and_starts_the_next(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=10.0, objects={BC_TAG_KEY: pointer("exp1-bc-u00000042")})
    controller, ledger, _ = make(tmp_path, cloud)
    start(controller, StepId.CLONE)
    assert controller.advance(TAG, yes=True) is Exit.OK
    active = ledger.active()
    assert active is not None and active.step is StepId.PPO_1M
    assert cloud.run.run_id == "exp1-ppo"


def test_advance_walks_the_probes_in_order(tmp_path: Path) -> None:
    objects = {
        f"runs/exp1-ppo/checkpoints/tags/milestone-{size}.json": pointer(f"m{size}")
        for size in ("1M", "2M")
    }
    cloud = FakeCloud(spend=95.0, objects=objects)
    controller, ledger, _ = make(tmp_path, cloud)
    start(controller, StepId.PROBES, probe=PROBES[0].name)
    assert controller.advance(TAG, yes=True) is Exit.OK
    active = ledger.active()
    assert active is not None and active.probe == PROBES[1].name


def test_advance_after_the_last_probe_tears_the_fleet_down(tmp_path: Path) -> None:
    key = "runs/exp1-ppo/checkpoints/tags/milestone-2M.json"
    cloud = FakeCloud(spend=120.0, objects={key: pointer("m2M")})
    controller, ledger, lines = make(tmp_path, cloud)
    for probe in PROBES[:-1]:
        ledger.usage_path(StepId.PROBES, probe.name).parent.mkdir(parents=True)
        ledger.usage_path(StepId.PROBES, probe.name).write_text("{}")
    start(controller, StepId.PROBES, probe=PROBES[-1].name)
    assert controller.advance(TAG, yes=True) is Exit.OK
    assert any(line.startswith("Step 7:") for line in lines)
    assert all(count == 0 for count in cloud.desired.values())
    assert ledger.active() is None


def test_unknown_probe_is_an_error(tmp_path: Path) -> None:
    controller, _, _ = make(tmp_path, FakeCloud())
    with pytest.raises(ValueError, match="unknown probe"):
        start(controller, StepId.PROBES, probe="nope")
