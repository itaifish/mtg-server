import json
from pathlib import Path

from mtg_toy.cli import main

EMF = {"_aws": {"Timestamp": 1}}


def write(path: Path, *records: dict[str, float]) -> Path:
    path.write_text("".join(json.dumps(EMF | record) + "\n" for record in records))
    return path


def test_a_clean_stage_passes_and_reports_rates(tmp_path: Path) -> None:
    actor = write(tmp_path / "actor.out", {"GamesPerSecond": 0.3, "EpisodesWritten": 10.0})
    learner = write(
        tmp_path / "learner.out",
        {"TrainedDecisionsPerSecond": 100.0, "EpisodesAccepted": 4.0, "Games": 2.0},
        {"TrainedDecisionsPerSecond": 300.0, "EpisodesAccepted": 10.0, "Games": 5.0},
    )
    out = tmp_path / "summary.json"
    code = main(
        ["check", "--actor-log", str(actor), "--learner-log", str(learner), "--out", str(out)]
    )
    assert code == 0
    summary = json.loads(out.read_text())
    assert summary["passed"]
    assert summary["actor"]["GamesPerSecond"] == 0.3
    assert summary["learner"]["TrainedDecisionsPerSecond"] == 200.0
    assert summary["learner"]["Games"] == 5.0


def test_learner_counters_are_taken_from_each_process_final_record(tmp_path: Path) -> None:
    first = write(tmp_path / "a.out", {"RejectedShardsMode": 0.0}, {"RejectedShardsMode": 0.0})
    second = write(tmp_path / "b.out", {"RejectedShardsMode": 1.0}, {"RejectedShardsMode": 1.0})
    out = tmp_path / "summary.json"
    code = main(["check", "--learner-log", str(first), str(second), "--out", str(out)])
    assert code == 1
    checks = {check["name"]: check for check in json.loads(out.read_text())["checks"]}
    assert checks["RejectedShardsMode"]["value"] == 1
