import pytest
from golden import shards

from mtg_contract.batch import batch_to_episode, episode_to_batch
from mtg_contract.episode import MAX_REWARD, MIN_REWARD, Episode, EpisodeEnd
from mtg_contract.sampling import to_float32

SHAPED_WIN = 0.875


@pytest.mark.parametrize("reward", [MIN_REWARD, -0.25, 0.0, SHAPED_WIN, MAX_REWARD])
def test_a_terminal_end_takes_any_reward_the_value_head_can_reach(reward: float) -> None:
    end = EpisodeEnd.from_flags(reward, terminal=True, turn_cap=False)
    assert end.reward == reward
    assert end.terminal


@pytest.mark.parametrize("reward", [-1.5, 1.000001, float("nan"), float("inf")])
def test_a_reward_outside_the_range_is_not_an_end(reward: float) -> None:
    with pytest.raises(ValueError, match="not a valid end"):
        EpisodeEnd.from_flags(reward, terminal=True, turn_cap=False)


def test_the_turn_cap_has_no_reward() -> None:
    with pytest.raises(ValueError, match="not a valid end"):
        EpisodeEnd.from_flags(SHAPED_WIN, terminal=False, turn_cap=True)


@pytest.mark.parametrize("reward", [SHAPED_WIN, -SHAPED_WIN])
def test_a_shaped_reward_round_trips_through_a_batch(reward: float) -> None:
    original = shards()[0].episodes[0]
    shaped = Episode(original.game, original.steps, EpisodeEnd(reward, True))
    read = batch_to_episode(episode_to_batch(shaped))
    assert read.end == EpisodeEnd(to_float32(reward), True)
