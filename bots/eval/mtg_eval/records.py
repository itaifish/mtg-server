"""Evaluation result files: Parquet with one row per game, as `mtg-bot eval` writes them."""

from collections.abc import Iterable, Sequence
from dataclasses import dataclass, fields
from enum import StrEnum
from pathlib import Path

import pyarrow as pa
import pyarrow.parquet as pq

from mtg_eval.scores import GameResult, Seat, SeatCell, seat_score


class ResultColumn(StrEnum):
    EVAL_ID = "eval_id"
    PLAY_DECK = "play_deck"
    DRAW_DECK = "draw_deck"
    BUNDLE = "bundle"
    GAME_SEED = "game_seed"
    PLAY_PLAYER = "play_player"
    DRAW_PLAYER = "draw_player"
    RESULT = "result"
    TURNS = "turns"
    PLAY_DECISIONS = "play_decisions"
    DRAW_DECISIONS = "draw_decisions"
    REFUSALS = "refusals"
    ORACLE_FAULTS = "oracle_faults"


RESULT_SCHEMA = pa.schema(
    [
        pa.field(ResultColumn.EVAL_ID, pa.utf8(), nullable=False),
        pa.field(ResultColumn.PLAY_DECK, pa.uint16(), nullable=False),
        pa.field(ResultColumn.DRAW_DECK, pa.uint16(), nullable=False),
        pa.field(ResultColumn.BUNDLE, pa.uint32(), nullable=False),
        pa.field(ResultColumn.GAME_SEED, pa.uint64(), nullable=False),
        pa.field(ResultColumn.PLAY_PLAYER, pa.utf8(), nullable=False),
        pa.field(ResultColumn.DRAW_PLAYER, pa.utf8(), nullable=False),
        pa.field(ResultColumn.RESULT, pa.utf8(), nullable=False),
        pa.field(ResultColumn.TURNS, pa.uint16(), nullable=False),
        pa.field(ResultColumn.PLAY_DECISIONS, pa.uint32(), nullable=False),
        pa.field(ResultColumn.DRAW_DECISIONS, pa.uint32(), nullable=False),
        pa.field(ResultColumn.REFUSALS, pa.uint32(), nullable=False),
        pa.field(ResultColumn.ORACLE_FAULTS, pa.uint32(), nullable=False),
    ]
)


@dataclass(frozen=True)
class GameRecord:
    """One evaluation game. A player is a label such as `bot:purposeful@1` or a checkpoint id."""

    eval_id: str
    play_deck: int
    draw_deck: int
    bundle: int
    game_seed: int
    play_player: str
    draw_player: str
    result: GameResult
    turns: int
    play_decisions: int
    draw_decisions: int
    refusals: int
    oracle_faults: int

    @property
    def cell(self) -> SeatCell:
        return SeatCell(self.play_deck, self.draw_deck)

    def player(self, seat: Seat) -> str:
        return self.play_player if seat is Seat.PLAY else self.draw_player

    def score(self, seat: Seat) -> float:
        return seat_score(self.result, seat)

    @property
    def decisions(self) -> int:
        return self.play_decisions + self.draw_decisions

    @property
    def timed_out(self) -> bool:
        return self.result is GameResult.TIMEOUT

    @property
    def faulted(self) -> bool:
        """The environment or the encoder gave the game up, so it was neither won nor lost. The
        record scores it as a draw for the paired statistics."""
        return self.oracle_faults > 0


_FIELD_NAMES = tuple(field.name for field in fields(GameRecord))


def records_table(records: Iterable[GameRecord]) -> pa.Table:
    rows = list(records)
    columns = {name: [getattr(row, name) for row in rows] for name in _FIELD_NAMES}
    columns[ResultColumn.RESULT] = [str(row.result) for row in rows]
    return pa.Table.from_pydict(columns, schema=RESULT_SCHEMA)


def write_records(path: Path, records: Iterable[GameRecord]) -> None:
    pq.write_table(records_table(records), path)


def table_records(table: pa.Table) -> list[GameRecord]:
    if not table.schema.remove_metadata().equals(RESULT_SCHEMA):
        raise ValueError("the table does not have the evaluation result schema")
    return [
        GameRecord(
            eval_id=str(row[ResultColumn.EVAL_ID]),
            play_deck=int(row[ResultColumn.PLAY_DECK]),
            draw_deck=int(row[ResultColumn.DRAW_DECK]),
            bundle=int(row[ResultColumn.BUNDLE]),
            game_seed=int(row[ResultColumn.GAME_SEED]),
            play_player=str(row[ResultColumn.PLAY_PLAYER]),
            draw_player=str(row[ResultColumn.DRAW_PLAYER]),
            result=GameResult(row[ResultColumn.RESULT]),
            turns=int(row[ResultColumn.TURNS]),
            play_decisions=int(row[ResultColumn.PLAY_DECISIONS]),
            draw_decisions=int(row[ResultColumn.DRAW_DECISIONS]),
            refusals=int(row[ResultColumn.REFUSALS]),
            oracle_faults=int(row[ResultColumn.ORACLE_FAULTS]),
        )
        for row in table.to_pylist()
    ]


def read_records(paths: Sequence[Path]) -> list[GameRecord]:
    records: list[GameRecord] = []
    for path in paths:
        records.extend(table_records(pq.read_table(path)))
    return records
