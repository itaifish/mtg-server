import json
from pathlib import Path

from mtg_toy.emf import final, last, mean, parse_line, read_records, totals

EMF = {"_aws": {"Timestamp": 1}}


def line(**values: float) -> str:
    return json.dumps(EMF | values)


def test_non_emf_lines_are_skipped() -> None:
    assert parse_line("actor stopped") is None
    assert parse_line(json.dumps({"EnvFault": 1})) is None
    assert parse_line("[1, 2]") is None


def test_only_numbers_are_kept() -> None:
    record = parse_line(json.dumps(EMF | {"EnvFault": 2, "RunId": "toy", "Ok": True}))
    assert record == {"EnvFault": 2.0}


def test_records_from_several_files(tmp_path: Path) -> None:
    first = tmp_path / "a.out"
    first.write_text(line(EnvFault=1) + "\nnoise\n" + line(EnvFault=2) + "\n")
    second = tmp_path / "b.out"
    second.write_text(line(Refusals=3) + "\n")
    records = read_records([first, second])
    assert len(records) == 3
    assert totals(records, ["EnvFault", "Refusals", "Missing"]) == {
        "EnvFault": 3,
        "Refusals": 3,
        "Missing": 0,
    }


def test_rates_and_gauges() -> None:
    records = [{"GamesPerSecond": 0.2}, {"Games": 5.0}, {"GamesPerSecond": 0.4, "Games": 9.0}]
    assert mean(records, "GamesPerSecond") == 0.30000000000000004
    assert mean(records, "Missing") is None
    assert last(records, "Games") == 9.0
    assert last(records, "Missing") is None
    assert final(records) == {"GamesPerSecond": 0.4, "Games": 9.0}
