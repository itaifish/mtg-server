import pytest

from mtg_contract.episode import (
    CheckpointId,
    ClonedSteps,
    Decision,
    Episode,
    EpisodeEnd,
    EpisodeGame,
)
from mtg_contract.spec import slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

DECK = 8
YES = spec().code("cand_kind", "yes")
YES_NO = spec().code("decision_kind", "yes_no")


def _obs(deck: int, candidates: int) -> ObsRow:
    constants = spec().constants
    cat = [0] * constants.F_CAT
    cat[slot(spec().cat_slots, "token_type").start] = spec().code("token_type", "global")
    token = Token(tuple(cat), (0.0,) * constants.F_NUM)
    candidate = EncodedCandidate(YES, (None, None), (0.0,) * constants.CAND_NUM)
    return ObsRow(deck, (token,), (candidate,) * candidates)


def _game() -> EpisodeGame:
    return EpisodeGame(bytes(16), 1, 0, DECK, 22, None)


def test_checkpoint_ids_carry_the_policy_version() -> None:
    checkpoint = CheckpointId.parse("run-7-u00000042")
    assert (checkpoint.run_id, checkpoint.policy_version) == ("run-7", 42)
    assert str(checkpoint) == "run-7-u00000042"
    assert str(CheckpointId("run", 123_456_789)) == "run-u123456789"


@pytest.mark.parametrize(
    "text", ["run-u42", "run-u0000004x", "-u00000001", "run00000001", "run-u000000001"]
)
def test_malformed_checkpoint_ids_fail(text: str) -> None:
    with pytest.raises(ValueError, match="run-id"):
        CheckpointId.parse(text)


def test_episode_ends_map_to_rewards_and_flags() -> None:
    for end in EpisodeEnd:
        assert EpisodeEnd.from_flags(end.reward, end.terminal, end.truncated) is end
    for reward, terminal, truncated in [(0.0, True, True), (0.0, False, False), (1.0, False, True)]:
        with pytest.raises(ValueError, match="not a valid end"):
            EpisodeEnd.from_flags(reward, terminal, truncated)


def test_forced_and_out_of_range_decisions_fail() -> None:
    with pytest.raises(ValueError, match="at least two"):
        Decision(1, YES_NO, _obs(DECK, 1), 0)
    with pytest.raises(ValueError, match="not one of the candidates"):
        Decision(1, YES_NO, _obs(DECK, 2), 2)


def test_episodes_need_decisions_of_their_deck() -> None:
    with pytest.raises(ValueError, match="at least one decision"):
        Episode(_game(), ClonedSteps(()), EpisodeEnd.TRUNCATED)
    with pytest.raises(ValueError, match="episode's deck"):
        Episode(_game(), ClonedSteps((Decision(1, YES_NO, _obs(9, 2), 1),)), EpisodeEnd.TRUNCATED)
    cloned = Episode(
        _game(), ClonedSteps((Decision(1, YES_NO, _obs(DECK, 2), 1),)), EpisodeEnd.TRUNCATED
    )
    assert cloned.policy_version == 0
