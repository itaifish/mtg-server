from datetime import timedelta

import pytest

from mtg_ops.ladder import (
    LADDER,
    LadderSchedule,
    ladder_plan,
    ladder_processes,
    ladder_script,
    ratings_key,
    results_prefix,
)
from mtg_ops.stack import STACK
from mtg_ops.steps import PATHS, SEAT_CELLS
from tests.fakes import START

TARGET = "exp1-ppo-u00000300"


def test_the_ladder_takes_at_most_a_tenth_of_the_actor_processes() -> None:
    assert ladder_processes(32) == 3
    assert ladder_processes(32) / 32 <= LADDER.actor_share
    assert ladder_processes(4) == 1


def test_the_first_ladder_of_a_run_plays_both_bots() -> None:
    plan = ladder_plan(TARGET, [], 32)
    assert plan.opponents == ("bot:random@1", "bot:purposeful@1")
    assert plan.eval_id == f"ladder-{TARGET}"


def test_a_later_ladder_plays_only_the_previous_target() -> None:
    plan = ladder_plan(
        TARGET, ["exp1-ppo-u00000100", "exp1-ppo-u00000200", "exp1-ppo-u00000250"], 32
    )
    assert plan.opponents == ("checkpoint:exp1-ppo-u00000250",)


def test_a_repeated_target_plays_the_ladder_before_it() -> None:
    plan = ladder_plan(TARGET, ["exp1-ppo-u00000200", TARGET], 32)
    assert plan.opponents == ("checkpoint:exp1-ppo-u00000200",)


def test_every_pairing_plays_both_seat_orders_on_one_seed_per_bundle() -> None:
    plan = ladder_plan(TARGET, [], 32)
    manifest = plan.manifest(1)
    target = f"checkpoint:{TARGET}"
    orders = {(pairing["play"], pairing["draw"]) for pairing in manifest["pairings"]}
    for opponent in plan.opponents:
        assert {(target, opponent), (opponent, target)} <= orders
    assert manifest["cells"] == list(SEAT_CELLS)
    assert manifest["first_bundle"] == plan.bundles_per_process
    assert manifest["bundles"] == plan.bundles_per_process
    assert manifest["output"] == "results-1.parquet"


def test_a_later_ladder_plays_as_many_games_as_the_first() -> None:
    first = ladder_plan(TARGET, [], 32)
    later = ladder_plan(TARGET, ["exp1-ppo-u00000200"], 32)
    assert first.games == later.games == 672
    assert later.bundles_per_process == 2 * first.bundles_per_process


def test_later_ladder_processes_play_separate_seeds() -> None:
    later = ladder_plan(TARGET, ["exp1-ppo-u00000200"], 32)
    starts = [later.manifest(index)["first_bundle"] for index in range(later.processes)]
    assert starts == [index * later.bundles_per_process for index in range(later.processes)]


def test_ladder_results_live_outside_the_shard_prefix_the_learner_reads() -> None:
    prefix = results_prefix("exp1-ppo", f"ladder-{TARGET}")
    assert prefix == f"runs/exp1-ppo/ladder/ladder-{TARGET}/"
    assert not prefix.startswith(PATHS.s3_shards("exp1-ppo"))
    assert not ratings_key("exp1-ppo").startswith(PATHS.s3_shards("exp1-ppo"))


def test_the_script_runs_one_core_containers_against_the_inference_service() -> None:
    plan = ladder_plan(TARGET, [], 32)
    script = ladder_script("exp1-ppo", plan, "abc")
    assert script.count("manifest-") >= plan.processes
    assert "--cpus 1" in script
    assert '--endpoint "$endpoint"' in script
    assert f"{STACK.registry}/mtg-bot-cpu:abc eval" in script
    assert script.count(f"--tagging {STACK.data_tag_key}={STACK.ladder_data_tag}") == 3
    assert "shards" not in script


def test_the_default_schedule_is_every_30_minutes_of_training() -> None:
    schedule = LadderSchedule()
    assert not schedule.due(START + timedelta(minutes=29), 50, START, 0)
    assert schedule.due(START + timedelta(minutes=30), 1, START, 0)


@pytest.mark.parametrize(("update", "due"), [(19, False), (20, True)])
def test_a_schedule_by_updates_ignores_the_clock(update: int, due: bool) -> None:
    schedule = LadderSchedule(every_updates=10)
    assert schedule.due(START + timedelta(hours=5), update, START, 10) is due
