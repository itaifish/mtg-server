from pathlib import Path

import pytest

from mtg_ops.steps import PROBES, SELF_PLAY, StepId
from tests.throttle_test import flag, started

SPEED_BONUS = "--speed-bonus"
LIFE_BONUS = "--life-bonus"
SCENARIO_SHARE = "--scenario-share"
# The values the PPO steps and the probes pass, as the actor's command line writes them.
TRAINING_SPEED_BONUS = "0.1"
TRAINING_LIFE_BONUS = "0.05"
TRAINING_SCENARIO_SHARE = "0.15"
# A failed early all-in must lose far more than the speed bonus gains.
LARGEST_SPEED_BONUS = 0.10
# The result of the game must decide more of a reward than the two bonuses together.
LARGEST_BONUS_SUM = 0.5
PPO_STEPS = [pytest.param(step, id=step.value) for step in (StepId.PPO_1M, StepId.PPO_2M)]
PROBE_NAMES = [pytest.param(probe.name, id=probe.name) for probe in PROBES]


@pytest.mark.parametrize("step", PPO_STEPS)
def test_a_self_play_step_shapes_the_reward_and_plays_scenarios(
    tmp_path: Path, step: StepId
) -> None:
    actor = started(tmp_path, step, None).run.actor_args
    assert flag(actor, SPEED_BONUS) == TRAINING_SPEED_BONUS
    assert flag(actor, LIFE_BONUS) == TRAINING_LIFE_BONUS
    assert flag(actor, SCENARIO_SHARE) == TRAINING_SCENARIO_SHARE


@pytest.mark.parametrize("probe", PROBE_NAMES)
def test_a_probe_shapes_the_reward_and_plays_no_scenario(tmp_path: Path, probe: str) -> None:
    actor = started(tmp_path, StepId.PROBES, probe).run.actor_args
    assert flag(actor, SPEED_BONUS) == TRAINING_SPEED_BONUS
    assert flag(actor, LIFE_BONUS) == TRAINING_LIFE_BONUS
    assert SCENARIO_SHARE not in actor


def test_behavior_cloning_keeps_the_plain_reward_and_plays_no_scenario(tmp_path: Path) -> None:
    actor = started(tmp_path, StepId.CLONE, None).run.actor_args
    for name in (SPEED_BONUS, LIFE_BONUS, SCENARIO_SHARE):
        assert name not in actor


def test_the_bonuses_leave_most_of_the_reward_to_the_result() -> None:
    assert SELF_PLAY.speed_bonus <= LARGEST_SPEED_BONUS
    assert SELF_PLAY.speed_bonus + SELF_PLAY.life_bonus < LARGEST_BONUS_SUM
