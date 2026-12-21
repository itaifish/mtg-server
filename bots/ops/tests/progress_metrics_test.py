from dataclasses import astuple
from pathlib import Path

import pytest

from mtg_ops.progress_metrics import ACTOR_METRICS, LEARNER_METRICS, fleet_metrics
from tests.fakes import START, FakeCloud

BOTS = Path(__file__).resolve().parents[2]
ACTOR_SOURCE = BOTS / "bot" / "src" / "metrics.rs"
LEARNER_SOURCES = (BOTS / "learner" / "mtg_learner" / "metrics.py",)


def test_the_actor_metric_names_are_the_ones_the_actors_emit() -> None:
    text = ACTOR_SOURCE.read_text()
    for name in astuple(ACTOR_METRICS):
        assert f'"{name}"' in text, name


def test_the_learner_metric_names_are_the_ones_the_learner_emits() -> None:
    text = "".join(path.read_text() for path in LEARNER_SOURCES)
    for name in astuple(LEARNER_METRICS):
        assert f'"{name}"' in text, name


def test_fleet_metrics_scale_the_per_process_rate_and_compute_the_stale_share() -> None:
    cloud = FakeCloud(
        metrics={
            ACTOR_METRICS.games_per_second: 0.5,
            LEARNER_METRICS.stale_episodes: 10.0,
            LEARNER_METRICS.accepted_episodes: 90.0,
            ACTOR_METRICS.backlog_rows: 4096.0,
            ACTOR_METRICS.throttled_seconds: 12.0,
            ACTOR_METRICS.inference_p99: 38.0,
        }
    )
    metrics = fleet_metrics(cloud, "exp1-ppo", 32, START, START)
    assert metrics.games_per_minute == pytest.approx(0.5 * 32 * 60)
    assert metrics.stale_episode_share == pytest.approx(0.1)
    assert metrics.learner_backlog_rows == 4096.0
    assert metrics.throttle_seconds == 12.0
    assert metrics.inference_p99_ms == 38.0


def test_metrics_without_datapoints_are_none() -> None:
    metrics = fleet_metrics(FakeCloud(), "exp1-ppo", 32, START, START)
    assert all(value is None for value in astuple(metrics))
