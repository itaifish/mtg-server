"""Encoded observation rows, mirroring `tensors.rs`. Numeric values are rounded to float32 on
construction, so a row equals itself after an Arrow round trip."""

import struct
from dataclasses import dataclass

from mtg_contract.sampling import to_float32
from mtg_contract.spec import slot, spec

TOKEN_TYPE = "token_type"
GLOBAL_TOKEN = "global"
LINK_SLOTS = ("link", "link_second")
LOW_BITS = 0x7FFF_FFFF


def _rounded(values: tuple[float, ...]) -> tuple[float, ...]:
    return tuple(to_float32(value) for value in values)


def total_order_key(value: float) -> int:
    """The integer whose order is IEEE 754 totalOrder on float32, as Rust's `f32::total_cmp`."""
    bits: int = struct.unpack("<i", struct.pack("<f", value))[0]
    return bits ^ LOW_BITS if bits < 0 else bits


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

    @property
    def links(self) -> tuple[int, ...]:
        return tuple(self.cat[slot(spec().cat_slots, name).start] for name in LINK_SLOTS)


@dataclass(frozen=True)
class EncodedCandidate:
    """`part` is the `card_parts.csv` row of the mode or activated ability the candidate picks,
    0 for none."""

    kind: int
    card: int | None
    refs: tuple[int | None, int | None]
    num: tuple[float, ...]
    part: int = 0

    def __post_init__(self) -> None:
        spec().name("cand_kind", self.kind)
        if self.kind == 0:
            raise ValueError("a candidate needs a cand_kind other than none")
        if self.card == 0:
            raise ValueError("a candidate names no card with None, not the pad row")
        if len(self.num) != spec().constants.CAND_NUM:
            raise ValueError("a candidate needs CAND_NUM numeric values")
        object.__setattr__(self, "num", _rounded(self.num))

    @property
    def card_code(self) -> int:
        return 0 if self.card is None else self.card

    def ref_codes(self) -> tuple[int, int]:
        no_ref = spec().constants.NO_REF
        first, second = (no_ref if ref is None else ref for ref in self.refs)
        return first, second

    def canonical_key(self) -> tuple[int, int, int, tuple[int, int], tuple[int, ...]]:
        """The canonical candidate order of `EncodedCandidate::canonical_cmp`."""
        return (
            self.kind,
            self.card_code,
            self.part,
            self.ref_codes(),
            tuple(total_order_key(value) for value in self.num),
        )


@dataclass(frozen=True)
class ObsRow:
    tokens: tuple[Token, ...]
    candidates: tuple[EncodedCandidate, ...]

    def __post_init__(self) -> None:
        constants = spec().constants
        if not 1 <= len(self.tokens) <= constants.MAX_TOKENS:
            raise ValueError(f"an observation needs 1 to MAX_TOKENS tokens, not {len(self.tokens)}")
        if self.tokens[0].token_type != spec().code(TOKEN_TYPE, GLOBAL_TOKEN):
            raise ValueError("token 0 must be the global token")
        if not 1 <= len(self.candidates) <= constants.MAX_CANDIDATES:
            raise ValueError("an observation needs 1 to MAX_CANDIDATES candidates")
        for token in self.tokens:
            for link in token.links:
                if link != constants.NO_REF and not 0 <= link < len(self.tokens):
                    raise ValueError(f"a token links to token {link} of {len(self.tokens)}")
        for candidate in self.candidates:
            for ref in candidate.refs:
                if ref is not None and not 0 <= ref < len(self.tokens):
                    raise ValueError(f"a candidate points at token {ref} of {len(self.tokens)}")
        keys = [candidate.canonical_key() for candidate in self.candidates]
        for position in range(1, len(keys)):
            if keys[position - 1] >= keys[position]:
                raise ValueError(f"candidate {position} is not in canonical order")
