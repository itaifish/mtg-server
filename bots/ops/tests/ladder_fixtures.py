"""Ladder result files as `mtg-bot eval` writes them, for the ladder tests."""

from __future__ import annotations

import pyarrow as pa
import pyarrow.parquet as pq
from mtg_eval.records import GameRecord, records_table
from mtg_eval.scores import GameResult

from mtg_ops.ladder import LadderPlan, checkpoint_label

STORM = 7
GORYOS = 9


def ladder_records(plan: LadderPlan, process: int) -> list[GameRecord]:
    """The target wins every game on the play. On the draw it loses, except against the random
    bot in even bundles, so it beats the random bot in three games of four."""
    target = checkpoint_label(plan.target)
    records: list[GameRecord] = []
    first = process * 2
    for bundle in range(first, first + 2):
        for opponent in plan.opponents:
            for play, draw in ((target, opponent), (opponent, target)):
                target_wins = play == target or (opponent == plan.opponents[0] and bundle % 2 == 0)
                result = (
                    GameResult.PLAY_WIN if (play == target) == target_wins else GameResult.DRAW_WIN
                )
                records.append(
                    GameRecord(
                        eval_id=plan.eval_id,
                        play_deck=STORM,
                        draw_deck=GORYOS,
                        bundle=bundle,
                        game_seed=bundle,
                        play_player=play,
                        draw_player=draw,
                        result=result,
                        turns=8,
                        play_decisions=40,
                        draw_decisions=40,
                        refusals=0,
                        oracle_faults=0,
                    )
                )
    return records


def parquet_bytes(records: list[GameRecord]) -> bytes:
    sink = pa.BufferOutputStream()
    pq.write_table(records_table(records), sink)
    return bytes(sink.getvalue().to_pybytes())
