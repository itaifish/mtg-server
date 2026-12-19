import pytest

from mtg_contract.episode import (
    BotOpponent,
    CheckpointId,
    ClonedSteps,
    Decision,
    Episode,
    EpisodeEnd,
    EpisodeGame,
    parse_opponent,
)
from mtg_contract.spec import slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

DECK = 8
YES = spec().code("cand_kind", "yes")
NO = spec().code("cand_kind", "no")
YES_NO = spec().code("decision_kind", "yes_no")


def _obs(deck: int, candidates: int) -> ObsRow:
    constants = spec().constants
    cat = [0] * constants.F_CAT
    cat[slot(spec().cat_slots, "token_type").start] = spec().code("token_type", "global")
    for name in ("link", "link_second"):
        cat[slot(spec().cat_slots, name).start] = constants.NO_REF
    token = Token(tuple(cat), (0.0,) * constants.F_NUM)
    kinds = (YES, NO)[:candidates]
    return ObsRow(
        deck,
        (token,),
        tuple(
            EncodedCandidate(kind, None, (None, None), (0.0,) * constants.CAND_NUM)
            for kind in kinds
        ),
    )


def _decision(game_step: int, deck: int = DECK) -> Decision:
    return Decision(game_step, 1, YES_NO, _obs(deck, 2), 1)


def _game() -> EpisodeGame:
    return EpisodeGame(bytes(16), 1, 2, 0, DECK, 22, BotOpponent("purposeful", "48a5f52"))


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


@pytest.mark.parametrize(
    "text", ["checkpoint:run-7-u00000042", "bot:purposeful@48a5f52", "bot:random@v1"]
)
def test_opponents_round_trip_through_their_text(text: str) -> None:
    assert str(parse_opponent(text)) == text


@pytest.mark.parametrize(
    "text", ["", "bot:purposeful", "bot:@v1", "human:alice", "checkpoint:run-u1", "bot:a b@v1"]
)
def test_malformed_opponents_fail(text: str) -> None:
    with pytest.raises(ValueError, match="not"):
        parse_opponent(text)


def test_episode_ends_map_to_rewards_and_flags() -> None:
    for end in EpisodeEnd:
        assert EpisodeEnd.from_flags(end.reward, end.terminal, end.turn_cap) is end
    for reward, terminal, turn_cap in [(0.0, True, True), (0.0, False, False), (1.0, False, True)]:
        with pytest.raises(ValueError, match="not a valid end"):
            EpisodeEnd.from_flags(reward, terminal, turn_cap)


def test_forced_and_out_of_range_decisions_fail() -> None:
    with pytest.raises(ValueError, match="at least two"):
        Decision(0, 1, YES_NO, _obs(DECK, 1), 0)
    with pytest.raises(ValueError, match="not one of the candidates"):
        Decision(0, 1, YES_NO, _obs(DECK, 2), 2)


def test_episodes_need_decisions_of_their_deck_in_game_order() -> None:
    with pytest.raises(ValueError, match="at least one decision"):
        Episode(_game(), ClonedSteps(()), EpisodeEnd.TURN_CAP)
    with pytest.raises(ValueError, match="episode's deck"):
        Episode(_game(), ClonedSteps((_decision(0, 9),)), EpisodeEnd.TURN_CAP)
    with pytest.raises(ValueError, match="game_step"):
        Episode(_game(), ClonedSteps((_decision(5), _decision(5))), EpisodeEnd.TURN_CAP)
    cloned = Episode(_game(), ClonedSteps((_decision(0), _decision(3))), EpisodeEnd.TURN_CAP)
    assert cloned.policy_version is None
