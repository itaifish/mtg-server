"""How the network reads each categorical token slot of `schema.json`."""

from __future__ import annotations

from dataclasses import dataclass
from enum import Enum, auto

from mtg_contract.spec import Spec, spec

CARD_VOCABULARY = "card_ids.csv"
POINTER_VOCABULARY = "token_ref"
RESERVED_VOCABULARY = "reserved"


class SlotRole(Enum):
    VOCABULARY = auto()
    CARD = auto()
    POINTER = auto()
    RESERVED = auto()


SPECIAL_ROLES = {
    CARD_VOCABULARY: SlotRole.CARD,
    POINTER_VOCABULARY: SlotRole.POINTER,
    RESERVED_VOCABULARY: SlotRole.RESERVED,
}


@dataclass(frozen=True)
class TokenLayout:
    """Columns of `tokens_cat`, grouped by how the network reads them.

    `vocabulary_columns` share one embedding table. Column `k` reads rows
    `vocabulary_offsets[k]` onward, so one lookup embeds every such slot.
    """

    vocabulary_columns: tuple[int, ...]
    vocabulary_offsets: tuple[int, ...]
    vocabulary_rows: int
    card_column: int
    pointer_columns: tuple[int, ...]
    card_rows: int
    deck_rows: int
    cand_kind_rows: int
    f_num: int
    cand_num: int


def _role(vocabulary: str | None) -> SlotRole:
    if vocabulary is None:
        raise ValueError("every categorical slot in schema.json names a vocabulary")
    return SPECIAL_ROLES.get(vocabulary, SlotRole.VOCABULARY)


def token_layout(contract: Spec | None = None) -> TokenLayout:
    contract = contract or spec()
    vocabulary_columns: list[int] = []
    offsets: list[int] = []
    pointers: list[int] = []
    cards: list[int] = []
    rows = 0
    for entry in contract.cat_slots:
        role = _role(entry.vocabulary)
        columns = range(entry.start, entry.start + entry.width)
        if role is SlotRole.VOCABULARY and entry.vocabulary is not None:
            capacity = contract.vocabularies[entry.vocabulary].capacity
            for column in columns:
                vocabulary_columns.append(column)
                offsets.append(rows)
                rows += capacity
        elif role is SlotRole.CARD:
            cards.extend(columns)
        elif role is SlotRole.POINTER:
            pointers.extend(columns)
    if len(cards) != 1:
        raise ValueError(f"schema.json has {len(cards)} card slots, the network reads one")
    constants = contract.constants
    return TokenLayout(
        vocabulary_columns=tuple(vocabulary_columns),
        vocabulary_offsets=tuple(offsets),
        vocabulary_rows=rows,
        card_column=cards[0],
        pointer_columns=tuple(pointers),
        card_rows=constants.CARD_CAPACITY,
        deck_rows=constants.DECK_CAPACITY,
        cand_kind_rows=contract.vocabularies["cand_kind"].capacity,
        f_num=constants.F_NUM,
        cand_num=constants.CAND_NUM,
    )
