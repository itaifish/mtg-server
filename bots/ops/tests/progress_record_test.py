import json
from pathlib import Path

from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.ladder_fit import PoolElo
from mtg_ops.ladder_runner import LadderRun
from mtg_ops.ledger import Ledger
from mtg_ops.monitor import MONITOR_TIMING, MonitoredStep, TrainingMonitor
from mtg_ops.progress_metrics import ACTOR_METRICS, FleetMetrics
from mtg_ops.progress_record import ProgressRecord
from mtg_ops.stack import STACK
from mtg_ops.steps import StepId
from tests.fakes import START, FakeClock, FakeCloud, manifest, pointer

RECORD = ProgressRecord.build(
    (START, "4", "exp1-ppo"),
    (412, 523_776, 109_870_112),
    FleetMetrics(1_843.2, 0.0, 61_440.0, 0.0, 41.7),
    37.12,
    PoolElo("checkpoint:exp1-ppo-u00000400", 1_012.4, 902.1, 1_131.8),
)


def test_a_record_survives_a_round_trip_through_its_json_line() -> None:
    line = RECORD.to_json()
    assert "\n" not in line
    assert ProgressRecord.from_json(line) == RECORD


def test_the_summary_is_one_line_with_every_field() -> None:
    summary = RECORD.summary()
    assert "\n" not in summary
    assert "learner_update=412" in summary
    assert "spend_usd=37.12" in summary
    assert "pool_elo=1012 [902, 1132]" in summary


def test_the_emf_set_has_the_run_dimension_and_skips_missing_values() -> None:
    record = ProgressRecord.build(
        (START, "3", "exp1-bc"), None, FleetMetrics(None, None, None, None, None), None, None
    )
    event = json.loads(record.emf())
    (directive,) = event["_aws"]["CloudWatchMetrics"]
    assert directive["Namespace"] == "MtgBots"
    assert directive["Dimensions"] == [["RunId"]]
    assert directive["Metrics"] == []
    full = json.loads(RECORD.emf())
    names = {metric["Name"] for metric in full["_aws"]["CloudWatchMetrics"][0]["Metrics"]}
    assert {"ProgressGamesPerMinute", "ProgressPoolElo", "ProgressSpend"} <= names
    assert full["ProgressPoolElo"] == 1_012.4
    assert full["RunId"] == "exp1-ppo"


def test_watch_writes_a_progress_record_every_15_minutes(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=12.0, metrics={ACTOR_METRICS.games_per_second: 0.4})
    lines: list[str] = []
    clock = FakeClock()
    controller = Controller(cloud, Ledger(tmp_path), clock, lines.append)
    assert controller.start(StartRequest(StepId.CLONE, "tag", yes=True)) is Exit.OK
    checkpoints = "runs/exp1-bc/checkpoints"
    cloud.objects[f"{checkpoints}/latest.json"] = pointer("exp1-bc-u00000009")
    cloud.objects[f"{checkpoints}/exp1-bc-u00000009/manifest.json"] = manifest(
        400_000, update=9, decisions=80_000_000
    )
    monitor = TrainingMonitor(
        cloud,
        clock,
        lines.append,
        MonitoredStep("3", LadderRun("exp1-bc", "tag", 32)),
        lambda: cloud.spend,
    )
    for _ in range(4):
        monitor.tick()
        clock.sleep(MONITOR_TIMING.progress_interval.total_seconds() / 3)
    body = cloud.objects["runs/exp1-bc/progress.jsonl"].decode().splitlines()
    assert len(body) == 2
    first = ProgressRecord.from_json(body[0])
    assert (first.learner_update, first.games_consumed) == (9, 400_000)
    assert first.games_per_minute == 0.4 * 32 * 60
    assert first.spend_usd == 12.0
    assert cloud.tags["runs/exp1-bc/progress.jsonl"] == STACK.progress_data_tag
    assert [event[:2] for event in cloud.log_events] == [(STACK.progress_log_group, "exp1-bc")] * 2

    printed: list[str] = []
    reader = Controller(cloud, Ledger(tmp_path), clock, printed.append)
    assert reader.progress(None, 1) is Exit.OK
    assert printed == [ProgressRecord.from_json(body[-1]).summary()]
