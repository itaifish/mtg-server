import pytest

from mtg_eval.scores import GameResult, Seat, SeatCell, seat_score, to_points


@pytest.mark.parametrize(
    ("result", "play", "draw"),
    [
        (GameResult.PLAY_WIN, 1.0, 0.0),
        (GameResult.DRAW_WIN, 0.0, 1.0),
        (GameResult.DRAW, 0.5, 0.5),
        (GameResult.TIMEOUT, 0.5, 0.5),
    ],
)
def test_seat_scores(result: GameResult, play: float, draw: float) -> None:
    assert seat_score(result, Seat.PLAY) == play
    assert seat_score(result, Seat.DRAW) == draw


def test_every_result_has_a_score_for_both_seats() -> None:
    for result in GameResult:
        assert seat_score(result, Seat.PLAY) + seat_score(result, Seat.DRAW) == 1.0


def test_seat_cell() -> None:
    cell = SeatCell(8, 22)
    assert cell.deck(Seat.PLAY) == 8
    assert cell.deck(Seat.DRAW) == 22
    assert cell.swapped() == SeatCell(22, 8)
    assert not cell.is_mirror
    assert SeatCell(8, 8).is_mirror
    assert cell.label() == "8v22"
    assert Seat.PLAY.other is Seat.DRAW


def test_points() -> None:
    assert to_points(0.375) == 37.5
