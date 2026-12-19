import pytest
from synthetic import GORYOS, STORM, game

from mtg_eval.bundles import BundleError
from mtg_eval.probes import ProbeSeat, ProbeSide, probe_gain
from mtg_eval.scores import GameResult, Seat, SeatCell

PROBE = "checkpoint:probe-storm-u00000010"
MAIN = "checkpoint:exp1-u00000200"


def test_non_mirror_side_seats() -> None:
    side = ProbeSide(STORM, GORYOS)
    assert side.seats == (
        ProbeSeat(SeatCell(STORM, GORYOS), Seat.PLAY),
        ProbeSeat(SeatCell(GORYOS, STORM), Seat.DRAW),
    )


def test_mirror_side_takes_both_seats() -> None:
    side = ProbeSide(GORYOS, GORYOS)
    assert side.seats == (
        ProbeSeat(SeatCell(GORYOS, GORYOS), Seat.PLAY),
        ProbeSeat(SeatCell(GORYOS, GORYOS), Seat.DRAW),
    )


def test_known_non_mirror_gain() -> None:
    play_cell, draw_cell = SeatCell(STORM, GORYOS), SeatCell(GORYOS, STORM)
    records = [
        # Play seat: probe scores [1, 1], baseline [0, 1]: differences [1, 0].
        game(play_cell, 0, PROBE, MAIN, GameResult.PLAY_WIN),
        game(play_cell, 0, MAIN, MAIN, GameResult.DRAW_WIN),
        game(play_cell, 1, PROBE, MAIN, GameResult.PLAY_WIN),
        game(play_cell, 1, MAIN, MAIN, GameResult.PLAY_WIN),
        # Draw seat: probe scores [0.5, 0], baseline [0, 0]: differences [0.5, 0].
        game(draw_cell, 0, MAIN, PROBE, GameResult.TIMEOUT),
        game(draw_cell, 0, MAIN, MAIN, GameResult.PLAY_WIN),
        game(draw_cell, 1, MAIN, PROBE, GameResult.PLAY_WIN),
        game(draw_cell, 1, MAIN, MAIN, GameResult.PLAY_WIN),
        # A matrix bundle with no probe game is not a pair.
        game(play_cell, 2, MAIN, MAIN, GameResult.PLAY_WIN),
    ]
    result = probe_gain(records, ProbeSide(STORM, GORYOS), PROBE, MAIN)
    assert result.gain.mean == pytest.approx(0.375)
    assert result.gain.count == 4
    assert result.differences[ProbeSeat(play_cell, Seat.PLAY)].tolist() == [1.0, 0.0]
    assert result.differences[ProbeSeat(draw_cell, Seat.DRAW)].tolist() == [0.5, 0.0]


def test_known_mirror_gain() -> None:
    cell = SeatCell(GORYOS, GORYOS)
    records = [
        game(cell, 0, PROBE, MAIN, GameResult.PLAY_WIN),
        game(cell, 0, MAIN, PROBE, GameResult.DRAW_WIN),
        game(cell, 0, MAIN, MAIN, GameResult.PLAY_WIN),
        game(cell, 1, PROBE, MAIN, GameResult.DRAW_WIN),
        game(cell, 1, MAIN, PROBE, GameResult.PLAY_WIN),
        game(cell, 1, MAIN, MAIN, GameResult.DRAW_WIN),
    ]
    # Play differences [1 - 1, 0 - 0] and draw differences [1 - 0, 0 - 1].
    result = probe_gain(records, ProbeSide(GORYOS, GORYOS), PROBE, MAIN)
    assert result.gain.mean == pytest.approx(0.0)
    assert result.gain.count == 4


def test_probe_game_without_baseline_is_an_error() -> None:
    records = [
        game(SeatCell(STORM, GORYOS), 0, PROBE, MAIN, GameResult.PLAY_WIN),
        game(SeatCell(GORYOS, STORM), 0, MAIN, PROBE, GameResult.PLAY_WIN),
        game(SeatCell(GORYOS, STORM), 0, MAIN, MAIN, GameResult.PLAY_WIN),
    ]
    with pytest.raises(BundleError, match="8v22 bundle 0 has no"):
        probe_gain(records, ProbeSide(STORM, GORYOS), PROBE, MAIN)
