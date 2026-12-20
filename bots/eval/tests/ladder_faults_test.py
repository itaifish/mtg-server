"""A game with an oracle fault stays out of the Bradley-Terry fit."""

import itertools
from dataclasses import replace

import numpy as np
from synthetic import GORYOS, STORM, simulate, with_faults

from mtg_eval.elo.ladder import LadderOptions, fit_ladder
from mtg_eval.records import GameRecord
from mtg_eval.scores import GameResult, SeatCell

PLAYERS = ("bot:random@1", "bot:purposeful@1")
ANCHOR = PLAYERS[0]
PLAY_WIN = 0.7
BUNDLES = 60
FAULTED = 40
RESAMPLES = 20
CELLS = [SeatCell(a, b) for a, b in itertools.product((STORM, GORYOS), repeat=2)]


def _games() -> list[GameRecord]:
    pairings = list(itertools.permutations(PLAYERS, 2))
    return simulate(np.random.default_rng(3), CELLS, BUNDLES, pairings, lambda *_: PLAY_WIN)


def test_faulted_games_do_not_move_the_ladder() -> None:
    games = _games()
    options = LadderOptions(resamples=RESAMPLES, seed=1)
    clean = fit_ladder(games, ANCHOR, options)
    faults = [
        with_faults(replace(game, result=GameResult.DRAW_WIN), 0, 1) for game in games[:FAULTED]
    ]
    with_faulted = fit_ladder([*games, *faults], ANCHOR, options)
    assert with_faulted.games == clean.games
    assert with_faulted.players == clean.players
