import json
from datetime import timedelta

from mtg_ops.cloud import CommandStatus
from mtg_ops.ladder import LADDER, LadderSchedule, ladder_plan, ratings_key, results_prefix
from mtg_ops.ladder_fit import RatingsEntry
from mtg_ops.ladder_runner import LadderRun, LadderRunner
from mtg_ops.stack import FLEETS, STACK, Fleet
from tests.fakes import FakeClock, FakeCloud, manifest, pointer
from tests.ladder_fixtures import ladder_records, parquet_bytes

RUN = "exp1-ppo"
CHECKPOINTS = f"runs/{RUN}/checkpoints"
FIRST = "exp1-ppo-u00000100"


def _cloud(target: str) -> FakeCloud:
    cloud = FakeCloud()
    cloud.desired[FLEETS[Fleet.ACTORS].asg_name] = 2
    cloud.objects[f"{CHECKPOINTS}/resume.json"] = pointer(target)
    cloud.objects[f"{CHECKPOINTS}/{target}/manifest.json"] = manifest(100_000, update=100)
    return cloud


def _runner(cloud: FakeCloud, clock: FakeClock, lines: list[str]) -> LadderRunner:
    return LadderRunner(cloud, clock, lines.append, LadderRun(RUN, "tag", 32), LadderSchedule())


def _upload(cloud: FakeCloud, target: str, earlier: list[str]) -> None:
    plan = ladder_plan(target, earlier, 32)
    for index, name in enumerate(plan.results_names()):
        key = f"{results_prefix(RUN, plan.eval_id)}{name}"
        cloud.objects[key] = parquet_bytes(ladder_records(plan, index))


def test_no_ladder_starts_before_30_minutes_of_training() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    runner.tick()
    assert cloud.scripts == {}


def test_a_ladder_runs_on_one_actor_host_and_its_fit_lands_next_to_progress() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    assert list(cloud.scripts) == [f"i-{FLEETS[Fleet.ACTORS].asg_name}-0"]
    assert any("672 games against bot:random@1, bot:purposeful@1" in line for line in lines)

    cloud.results[f"command-i-{FLEETS[Fleet.ACTORS].asg_name}-0"] = CommandStatus.IN_PROGRESS
    runner.tick()
    assert runner.latest_rating() is None

    del cloud.results[f"command-i-{FLEETS[Fleet.ACTORS].asg_name}-0"]
    _upload(cloud, FIRST, [])
    runner.tick()
    entry = RatingsEntry.from_json(cloud.objects[ratings_key(RUN)].decode().strip())
    assert entry.target == FIRST
    assert cloud.tags[ratings_key(RUN)] == STACK.ladder_data_tag
    rating = runner.latest_rating()
    assert rating is not None
    assert rating.player == f"checkpoint:{FIRST}"
    assert rating.low <= rating.elo <= rating.high
    random = next(item for item in entry.ratings if item.player == LADDER.random_bot)
    assert random.elo == 500.0
    assert any("pool Elo" in line for line in lines)


def test_a_target_is_never_laddered_twice_and_the_next_one_plays_it() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    _upload(cloud, FIRST, [])
    runner.tick()
    cloud.scripts.clear()
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    assert cloud.scripts == {}

    second = "exp1-ppo-u00000200"
    cloud.objects[f"{CHECKPOINTS}/resume.json"] = pointer(second)
    cloud.objects[f"{CHECKPOINTS}/{second}/manifest.json"] = manifest(200_000, update=200)
    runner.tick()
    (script,) = cloud.scripts.values()
    assert f"checkpoint:{FIRST}" in script


def test_a_failed_ladder_leaves_no_rating() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    cloud.command_status = CommandStatus.FAILED
    runner.tick()
    assert ratings_key(RUN) not in cloud.objects
    assert any("Failed" in line for line in lines)


def test_the_ladder_waits_for_the_actor_hosts() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    cloud.desired[FLEETS[Fleet.ACTORS].asg_name] = 0
    runner = _runner(cloud, clock, lines)
    clock.sleep(timedelta(hours=1).total_seconds())
    runner.tick()
    assert cloud.scripts == {}
    assert json.loads(cloud.objects[f"{CHECKPOINTS}/resume.json"])["checkpoint_id"] == FIRST


def test_a_ladder_that_finds_an_earlier_one_running_says_so_and_waits_for_the_next() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    cloud.command_status = CommandStatus.FAILED
    cloud.command_stderr = f"{LADDER.busy_message}\n"
    runner.tick()
    assert any("did not start" in line for line in lines)
    assert not any(" Failed" in line for line in lines)
    cloud.scripts.clear()
    runner.tick()
    assert cloud.scripts == {}
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    assert len(cloud.scripts) == 1


ACTOR_HOSTS = tuple(f"i-{FLEETS[Fleet.ACTORS].asg_name}-{index}" for index in range(2))


def test_a_ladder_skips_an_actor_host_that_run_command_cannot_reach() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    cloud.offline.add(ACTOR_HOSTS[0])
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    assert list(cloud.scripts) == [ACTOR_HOSTS[1]]


def test_a_host_that_ends_before_the_send_skips_the_ladder_and_the_next_tick_retries() -> None:
    cloud, clock = _cloud(FIRST), FakeClock()
    cloud.gone.add(ACTOR_HOSTS[0])
    lines: list[str] = []
    runner = _runner(cloud, clock, lines)
    clock.sleep(LADDER.every_minutes * 60)
    runner.tick()
    assert cloud.scripts == {}
    assert any("did not start" in line and ACTOR_HOSTS[0] in line for line in lines)

    cloud.gone.clear()
    runner.tick()
    assert list(cloud.scripts) == [ACTOR_HOSTS[0]]
