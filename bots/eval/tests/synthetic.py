"""Synthetic evaluation games for tests. No real games exist yet."""

from collections.abc import Callable
from dataclasses import replace

import numpy as np

from mtg_eval.records import GameRecord
from mtg_eval.scores import GameResult, SeatCell

EVAL_ID = "synthetic"
STORM = 8
GORYOS = 22
PILOT = "checkpoint:exp1-u00000200"
PURPOSEFUL = "bot:purposeful@1"
RANDOM = "bot:random@1"
TURNS = 9
DECISIONS = 40


def game(
    cell: SeatCell,
    bundle: int,
    play_player: str,
    draw_player: str,
    result: GameResult,
) -> GameRecord:
    return GameRecord(
        eval_id=EVAL_ID,
        play_deck=cell.play_deck,
        draw_deck=cell.draw_deck,
        bundle=bundle,
        game_seed=bundle * 1_000 + cell.play_deck * 31 + cell.draw_deck,
        play_player=play_player,
        draw_player=draw_player,
        result=result,
        turns=TURNS,
        play_decisions=DECISIONS,
        draw_decisions=DECISIONS,
        refusals=0,
        oracle_faults=0,
    )


def with_faults(record: GameRecord, refusals: int, oracle_faults: int) -> GameRecord:
    return replace(record, refusals=refusals, oracle_faults=oracle_faults)


def draw_result(rng: np.random.Generator, play_win: float, draw_rate: float = 0.0) -> GameResult:
    roll = rng.random()
    if roll < draw_rate:
        return GameResult.DRAW
    return (
        GameResult.PLAY_WIN
        if roll < draw_rate + (1 - draw_rate) * play_win
        else GameResult.DRAW_WIN
    )


type WinRate = Callable[[str, str, SeatCell], float]


def simulate(
    rng: np.random.Generator,
    cells: list[SeatCell],
    bundles: int,
    pairings: list[tuple[str, str]],
    play_win: WinRate,
) -> list[GameRecord]:
    """Every pairing plays every bundle of every seat-cell."""
    return [
        game(cell, bundle, play, draw, draw_result(rng, play_win(play, draw, cell)))
        for cell in cells
        for bundle in range(bundles)
        for play, draw in pairings
    ]
