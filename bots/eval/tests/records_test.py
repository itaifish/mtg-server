from dataclasses import fields
from pathlib import Path

import pyarrow as pa
import pytest
from synthetic import GORYOS, PILOT, PURPOSEFUL, STORM, game, with_faults

from mtg_eval.records import (
    RESULT_SCHEMA,
    GameRecord,
    ResultColumn,
    read_records,
    records_table,
    table_records,
    write_records,
)
from mtg_eval.scores import GameResult, SeatCell


def test_record_fields_match_the_columns() -> None:
    assert [field.name for field in fields(GameRecord)] == [column.value for column in ResultColumn]
    assert RESULT_SCHEMA.names == [column.value for column in ResultColumn]


def test_parquet_round_trip(tmp_path: Path) -> None:
    records = [
        with_faults(game(SeatCell(STORM, GORYOS), 0, PILOT, PURPOSEFUL, GameResult.TIMEOUT), 1, 2),
        game(SeatCell(GORYOS, GORYOS), 7, PURPOSEFUL, PILOT, GameResult.DRAW_WIN),
    ]
    path = tmp_path / "results.parquet"
    write_records(path, records)
    assert read_records([path, path]) == records + records


def test_rewriting_gives_identical_bytes(tmp_path: Path) -> None:
    records = [
        game(SeatCell(STORM, GORYOS), b, PILOT, PILOT, GameResult.PLAY_WIN) for b in range(5)
    ]
    first, second = tmp_path / "a.parquet", tmp_path / "b.parquet"
    write_records(first, records)
    write_records(second, records)
    assert first.read_bytes() == second.read_bytes()


def test_rejects_another_schema() -> None:
    table = records_table([]).drop_columns([ResultColumn.TURNS.value])
    with pytest.raises(ValueError, match="evaluation result schema"):
        table_records(table)


def test_rejects_an_unknown_result() -> None:
    table = records_table([game(SeatCell(STORM, GORYOS), 0, PILOT, PILOT, GameResult.DRAW)])
    bad = table.set_column(
        RESULT_SCHEMA.get_field_index(ResultColumn.RESULT),
        RESULT_SCHEMA.field(ResultColumn.RESULT),
        pa.array(["concede"]),
    )
    with pytest.raises(ValueError, match="concede"):
        table_records(bad)


def test_record_accessors() -> None:
    record = game(SeatCell(STORM, GORYOS), 0, PILOT, PURPOSEFUL, GameResult.TIMEOUT)
    assert record.timed_out
    assert record.decisions == 80
    assert record.cell == SeatCell(STORM, GORYOS)
