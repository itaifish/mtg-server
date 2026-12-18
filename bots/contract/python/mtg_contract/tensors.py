"""Encoded observation rows, mirroring `tensors.rs`. Numeric values are rounded to
float32 on construction, so a row equals itself after an Arrow round trip."""

from dataclasses import dataclass

from mtg_contract.sampling import to_float32
from mtg_contract.spec import slot, spec

TOKEN_TYPE = "token_type"
GLOBAL_TOKEN = "global"
CAND_REFS = 2


def _rounded(values: tuple[float, ...]) -> tuple[float, ...]:
    return tuple(to_float32(value) for value in values)


@dataclass(frozen=True)
class Token:
    cat: tuple[int, ...]
    num: tuple[float, ...]

    def __post_init__(self) -> None:
        constants = spec().constants
        if len(self.cat) != constants.F_CAT or len(self.num) != constants.F_NUM:
            raise ValueError("a token needs F_CAT categorical and F_NUM numeric values")
        object.__setattr__(self, "num", _rounded(self.num))

    @property
    def token_type(self) -> int:
        return self.cat[slot(spec().cat_slots, TOKEN_TYPE).start]


@dataclass(frozen=True)
class EncodedCandidate:
    kind: int
    refs: tuple[int | None, int | None]
    num: tuple[float, ...]

    def __post_init__(self) -> None:
        spec().name("cand_kind", self.kind)
        if self.kind == 0:
            raise ValueError("a candidate needs a cand_kind other than none")
        if len(self.num) != spec().constants.CAND_NUM:
            raise ValueError("a candidate needs CAND_NUM numeric values")
        object.__setattr__(self, "num", _rounded(self.num))

    def ref_codes(self) -> tuple[int, int]:
        no_ref = spec().constants.NO_REF
        first, second = (no_ref if ref is None else ref for ref in self.refs)
        return first, second


@dataclass(frozen=True)
class ObsRow:
    deck: int
    tokens: tuple[Token, ...]
    candidates: tuple[EncodedCandidate, ...]

    def __post_init__(self) -> None:
        if not 1 <= len(self.tokens) <= spec().constants.MAX_TOKENS:
            raise ValueError(f"an observation needs 1 to MAX_TOKENS tokens, not {len(self.tokens)}")
        if self.tokens[0].token_type != spec().code(TOKEN_TYPE, GLOBAL_TOKEN):
            raise ValueError("token 0 must be the global token")
        if not self.candidates:
            raise ValueError("an observation needs at least one candidate")
        for candidate in self.candidates:
            for ref in candidate.refs:
                if ref is not None and not 0 <= ref < len(self.tokens):
                    raise ValueError(f"a candidate points at token {ref} of {len(self.tokens)}")
