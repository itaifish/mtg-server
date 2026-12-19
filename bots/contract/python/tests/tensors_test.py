import pytest

from mtg_contract.spec import slot, spec
from mtg_contract.tensors import EncodedCandidate, ObsRow, Token, total_order_key

PASS = spec().code("cand_kind", "pass_priority")
CAST = spec().code("cand_kind", "cast_spell")
NOT_FLOAT32 = 0.1
ORDERED_FLOATS = (-1.5, -0.0, 0.0, 1e-30, 2.5)


def _token(token_type: str) -> Token:
    cat = [0] * spec().constants.F_CAT
    cat[slot(spec().cat_slots, "token_type").start] = spec().code("token_type", token_type)
    for name in ("link", "link_second"):
        cat[slot(spec().cat_slots, name).start] = spec().constants.NO_REF
    return Token(tuple(cat), (0.0,) * spec().constants.F_NUM)


def _candidate(kind: int, refs: tuple[int | None, int | None]) -> EncodedCandidate:
    return EncodedCandidate(kind, None, refs, (0.0,) * spec().constants.CAND_NUM)


def test_a_valid_row_builds() -> None:
    row = ObsRow(3, (_token("global"), _token("player")), (_candidate(CAST, (1, None)),))
    assert row.candidates[0].ref_codes() == (1, spec().constants.NO_REF)


def test_the_global_token_comes_first() -> None:
    with pytest.raises(ValueError, match="global token"):
        ObsRow(0, (_token("player"),), (_candidate(PASS, (None, None)),))


def test_token_and_candidate_counts_are_bounded() -> None:
    with pytest.raises(ValueError, match="MAX_TOKENS"):
        ObsRow(0, (), (_candidate(PASS, (None, None)),))
    too_many = (_token("global"),) + (_token("object"),) * spec().constants.MAX_TOKENS
    with pytest.raises(ValueError, match="MAX_TOKENS"):
        ObsRow(0, too_many, (_candidate(PASS, (None, None)),))
    with pytest.raises(ValueError, match="MAX_CANDIDATES"):
        ObsRow(0, (_token("global"),), ())


def test_references_must_point_at_tokens() -> None:
    with pytest.raises(ValueError, match="points at token 1"):
        ObsRow(0, (_token("global"),), (_candidate(CAST, (None, 1)),))


def test_candidates_must_be_in_canonical_order_without_duplicates() -> None:
    pass_ = _candidate(PASS, (None, None))
    with pytest.raises(ValueError, match="canonical"):
        ObsRow(0, (_token("global"),), (_candidate(CAST, (None, None)), pass_))
    with pytest.raises(ValueError, match="canonical"):
        ObsRow(0, (_token("global"),), (pass_, pass_))


def test_the_float_order_matches_rust_total_cmp() -> None:
    keys = [total_order_key(value) for value in ORDERED_FLOATS]
    assert keys == sorted(keys)
    assert len(set(keys)) == len(keys)


def test_numeric_values_are_rounded_to_float32() -> None:
    num = (NOT_FLOAT32,) + (0.0,) * (spec().constants.F_NUM - 1)
    token = Token(_token("global").cat, num)
    assert token.num[0] != NOT_FLOAT32
    assert Token(token.cat, token.num) == token
