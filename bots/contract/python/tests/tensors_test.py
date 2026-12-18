import pytest

from mtg_contract.spec import slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token

PASS = spec().code("cand_kind", "pass_priority")
NOT_FLOAT32 = 0.1


def _token(token_type: str) -> Token:
    cat = [0] * spec().constants.F_CAT
    cat[slot(spec().cat_slots, "token_type").start] = spec().code("token_type", token_type)
    return Token(tuple(cat), (0.0,) * spec().constants.F_NUM)


def _candidate(refs: tuple[int | None, int | None]) -> EncodedCandidate:
    return EncodedCandidate(PASS, refs, (0.0,) * spec().constants.CAND_NUM)


def test_a_valid_row_builds() -> None:
    row = ObsRow(3, (_token("global"), _token("player")), (_candidate((1, None)),))
    assert row.candidates[0].ref_codes() == (1, spec().constants.NO_REF)


def test_the_global_token_comes_first() -> None:
    with pytest.raises(ValueError, match="global token"):
        ObsRow(0, (_token("player"),), (_candidate((None, None)),))


def test_token_counts_are_bounded() -> None:
    with pytest.raises(ValueError, match="MAX_TOKENS"):
        ObsRow(0, (), (_candidate((None, None)),))
    too_many = (_token("global"),) + (_token("object"),) * spec().constants.MAX_TOKENS
    with pytest.raises(ValueError, match="MAX_TOKENS"):
        ObsRow(0, too_many, (_candidate((None, None)),))


def test_candidates_are_required_and_must_point_at_tokens() -> None:
    with pytest.raises(ValueError, match="at least one candidate"):
        ObsRow(0, (_token("global"),), ())
    with pytest.raises(ValueError, match="points at token 1"):
        ObsRow(0, (_token("global"),), (_candidate((None, 1)),))


def test_numeric_values_are_rounded_to_float32() -> None:
    num = (NOT_FLOAT32,) + (0.0,) * (spec().constants.F_NUM - 1)
    token = Token(_token("global").cat, num)
    assert token.num[0] != NOT_FLOAT32
    assert Token(token.cat, token.num) == token
