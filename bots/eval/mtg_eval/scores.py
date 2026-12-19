"""Game results, seats, seat-cells and the per-seat score of a result."""

from dataclasses import dataclass
from enum import IntEnum, StrEnum
from types import MappingProxyType
from typing import Final


class Seat(IntEnum):
    """The contract's `seat` vocabulary: 0 is on the play."""

    PLAY = 0
    DRAW = 1

    @property
    def other(self) -> "Seat":
        return Seat.DRAW if self is Seat.PLAY else Seat.PLAY


class GameResult(StrEnum):
    PLAY_WIN = "play_win"
    DRAW_WIN = "draw_win"
    DRAW = "draw"
    TIMEOUT = "timeout"


@dataclass(frozen=True)
class _Scores:
    win: float = 1.0
    draw: float = 0.5
    loss: float = 0.0
    points_per_unit: float = 100.0


SCORES: Final = _Scores()

SEAT_SCORE: Final = MappingProxyType(
    {
        GameResult.PLAY_WIN: {Seat.PLAY: SCORES.win, Seat.DRAW: SCORES.loss},
        GameResult.DRAW_WIN: {Seat.PLAY: SCORES.loss, Seat.DRAW: SCORES.win},
        GameResult.DRAW: {Seat.PLAY: SCORES.draw, Seat.DRAW: SCORES.draw},
        GameResult.TIMEOUT: {Seat.PLAY: SCORES.draw, Seat.DRAW: SCORES.draw},
    }
)


def seat_score(result: GameResult, seat: Seat) -> float:
    """Win 1, draw or timeout 0.5, loss 0."""
    return SEAT_SCORE[result][seat]


def to_points(fraction: float) -> float:
    return fraction * SCORES.points_per_unit


@dataclass(frozen=True, order=True)
class SeatCell:
    """An ordered (play deck, draw deck) pair of contract deck ids. A mirror is one seat-cell."""

    play_deck: int
    draw_deck: int

    @property
    def is_mirror(self) -> bool:
        return self.play_deck == self.draw_deck

    def deck(self, seat: Seat) -> int:
        return self.play_deck if seat is Seat.PLAY else self.draw_deck

    def swapped(self) -> "SeatCell":
        return SeatCell(self.draw_deck, self.play_deck)

    def label(self) -> str:
        return f"{self.play_deck}v{self.draw_deck}"
