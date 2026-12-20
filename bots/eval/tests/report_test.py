import json
import shutil
from pathlib import Path

import numpy as np
import pytest
from synthetic import GORYOS, PILOT, PURPOSEFUL, RANDOM, STORM, game, simulate, with_faults

from mtg_eval.cli import main
from mtg_eval.records import GameRecord, write_records
from mtg_eval.report.build import build_report
from mtg_eval.report.kill_rules import Rule, Verdict
from mtg_eval.report.manifest import load_manifest
from mtg_eval.report.render import JSON_NAME, MARKDOWN_NAME, report_json
from mtg_eval.scores import GameResult, SeatCell

FIXTURES = Path(__file__).resolve().parents[2] / "contract" / "fixtures"
CELLS = [
    SeatCell(STORM, GORYOS),
    SeatCell(GORYOS, STORM),
    SeatCell(STORM, STORM),
    SeatCell(GORYOS, GORYOS),
]
PROBE_1M = "checkpoint:probe-1m-u00000010"
PROBE_2M = "checkpoint:probe-2m-u00000010"
MAIN_1M = "checkpoint:exp1-u00000100"


def _rates(play: str, draw: str, cell: SeatCell) -> float:
    del cell
    table = {
        (PILOT, PILOT): 0.5,
        (PURPOSEFUL, PILOT): 0.2,
        (PILOT, PURPOSEFUL): 0.8,
        (PROBE_2M, PILOT): 0.6,
        (PILOT, PROBE_2M): 0.4,
        (PROBE_1M, MAIN_1M): 0.62,
        (MAIN_1M, PROBE_1M): 0.38,
        (MAIN_1M, MAIN_1M): 0.5,
        (RANDOM, PILOT): 0.05,
        (PILOT, RANDOM): 0.95,
        (RANDOM, PURPOSEFUL): 0.1,
        (PURPOSEFUL, RANDOM): 0.9,
        (RANDOM, RANDOM): 0.5,
        (PURPOSEFUL, PURPOSEFUL): 0.5,
    }
    return table[play, draw]


def _records() -> list[GameRecord]:
    rng = np.random.default_rng(21)
    pairings = [
        (PILOT, PILOT),
        (PURPOSEFUL, PILOT),
        (PILOT, PURPOSEFUL),
        (PROBE_2M, PILOT),
        (PILOT, PROBE_2M),
        (PROBE_1M, MAIN_1M),
        (MAIN_1M, PROBE_1M),
        (MAIN_1M, MAIN_1M),
        (RANDOM, PILOT),
        (PILOT, RANDOM),
        (RANDOM, PURPOSEFUL),
        (PURPOSEFUL, RANDOM),
    ]
    records = simulate(rng, CELLS, 300, pairings, _rates)
    records.append(with_faults(game(CELLS[0], 999, RANDOM, RANDOM, GameResult.TIMEOUT), 1, 0))
    return records


def _write_run(directory: Path) -> Path:
    write_records(directory / "results.parquet", _records())
    shutil.copy(FIXTURES / "selfplay.python.arrows", directory / "selfplay.arrows")
    files = {
        "u.json": {
            "decisions": 193,
            "trained": 7_381,
            "inferred": 46_965,
            "core_games": 1.18,
            "gpu_price": 0.44,
            "core_price": 0.013,
        },
        "spend.json": [{"step": "1", "cumulative": 0.6}, {"step": "2", "cumulative": 3.9}],
        "tests.json": {"leak": True, "parity": True, "oracle": True},
        "faults.json": {"refusals": 0, "oracle_faults": 0},
    }
    for name, content in files.items():
        (directory / name).write_text(json.dumps(content))
    probes = [
        {
            "probe_deck": STORM,
            "other_deck": GORYOS,
            "at_1m": {"probe": PROBE_1M, "main": MAIN_1M},
            "at_2m": {"probe": PROBE_2M, "main": PILOT},
        },
    ]
    manifest = {
        "eval_id": "synthetic",
        "pilot": PILOT,
        "baseline": PURPOSEFUL,
        "results": ["results.parquet"],
        "shards": ["selfplay.arrows"],
        "unit_costs": "u.json",
        "spend": "spend.json",
        "tests": "tests.json",
        "actor_faults": "faults.json",
        "probes": probes,
        "elo": {"anchor": RANDOM, "resamples": 20},
    }
    path = directory / "manifest.json"
    path.write_text(json.dumps(manifest))
    return path


def test_report_from_files(tmp_path: Path) -> None:
    report = build_report(load_manifest(_write_run(tmp_path)))
    verdicts = {result.rule: result.verdict for result in report.rules}
    assert verdicts == {
        Rule.K1: Verdict.PASS,
        Rule.K2: Verdict.PASS,
        Rule.K3: Verdict.PASS,
        Rule.K4: Verdict.PASS,
        Rule.K5: Verdict.PASS,
    }
    assert len(report.uplift) == 4
    for result in report.uplift:
        assert result.both.points().low < 30 < result.both.points().high
    [probe] = report.probes
    assert probe.at_1m is not None
    assert probe.at_2m.count == 600
    assert report.ladder is not None
    assert report.ladder.players[RANDOM].value == 500
    assert report.faults.refusals == 1
    assert report.faults.decisions == 4 + sum(r.decisions for r in _records())
    # Sorted seat-cells: 8v8, 8v22, 22v8, 22v22.
    assert [row.timeouts for row in report.eval_timeouts] == [0, 1, 0, 0]
    # The fixture's turn-capped self-play episode plays a list that is not a preset.
    assert sum(row.timeouts for row in report.shard_timeouts) == 0


def test_cli_writes_both_files(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    manifest = _write_run(tmp_path)
    out = tmp_path / "out"
    main(["report", "--manifest", str(manifest), "--out", str(out)])
    printed = json.loads(capsys.readouterr().out)
    assert [entry["verdict"] for entry in printed] == ["pass"] * 5
    written = json.loads((out / JSON_NAME).read_text())
    assert written == json.loads(json.dumps(report_json(build_report(load_manifest(manifest)))))
    markdown = (out / MARKDOWN_NAME).read_text()
    assert "| K2 | pass |" in markdown
    assert "Pool Elo" in markdown


def test_a_failed_test_kills(tmp_path: Path) -> None:
    manifest = _write_run(tmp_path)
    (tmp_path / "tests.json").write_text(json.dumps({"leak": False}))
    report = build_report(load_manifest(manifest))
    assert report.rules[4].verdict is Verdict.KILL


def test_manifest_needs_pilot_and_baseline_together(tmp_path: Path) -> None:
    path = tmp_path / "manifest.json"
    path.write_text(json.dumps({"eval_id": "x", "pilot": PILOT}))
    with pytest.raises(ValueError, match="both pilot and baseline"):
        load_manifest(path)


def test_empty_manifest_reports_nothing_measured(tmp_path: Path) -> None:
    path = tmp_path / "manifest.json"
    path.write_text(json.dumps({"eval_id": "x"}))
    report = build_report(load_manifest(path))
    assert {result.verdict for result in report.rules} == {Verdict.NOT_MEASURED}


def test_cli_planning_and_gate(capsys: pytest.CaptureFixture[str]) -> None:
    main(["plan", "--half-width", "0.02", "--alpha", "0.025", "--family", "462"])
    assert json.loads(capsys.readouterr().out) == {
        "fixed_bonferroni": 10_187,
        "normal_mixture": 14_888,
    }
    main(["timeout-gate", "--events", "15", "--trials", "2401"])
    gate = json.loads(capsys.readouterr().out)
    assert gate["passes"]
    assert gate["max_events_at_trials"] == 15
    assert gate["min_trials_at_zero"] == 299


def test_cli_uplift_elo_and_coverage(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    results = tmp_path / "results.parquet"
    write_records(results, _records())
    main(["uplift", "--results", str(results), "--pilot", PILOT, "--baseline", PURPOSEFUL])
    assert len(json.loads(capsys.readouterr().out)) == 4
    main(["elo", "--results", str(results), "--anchor", RANDOM, "--resamples", "5"])
    assert json.loads(capsys.readouterr().out)[RANDOM]["value"] == 500
    main(
        [
            "coverage",
            "--rate",
            "0.6",
            "--alpha",
            "0.05",
            "--half-width",
            "0.05",
            "--max-bundles",
            "2000",
            "--repetitions",
            "20",
        ]
    )
    assert json.loads(capsys.readouterr().out)["repetitions"] == 20
