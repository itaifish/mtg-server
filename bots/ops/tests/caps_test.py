from mtg_ops.caps import check_caps
from mtg_ops.steps import STEPS, StepId


def test_the_hard_stop_binds_only_when_it_is_tighter() -> None:
    step = STEPS[StepId.PPO_2M]
    assert check_caps(step, 320.5, 24.5).allowed
    assert not check_caps(step, 320.6, 24.5).allowed
    assert check_caps(step, 0.0, 0.0).cap_name == "step 5 cumulative cap"
