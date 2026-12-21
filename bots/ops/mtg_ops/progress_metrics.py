"""The CloudWatch metrics a progress record reads, as the actors and the learner emit them.

The actors emit their metrics with no dimension, and the learner emits its metrics with the
`RunId` dimension (`bots/bot/src/metrics.rs`, `bots/learner/mtg_learner/metrics.py`).
`tests/progress_metrics_test.py` fails when a name here no longer appears in those files.

- Each actor process reports its games per second for each metrics window. The average over
  the window, times the actor processes, is the fleet's rate.
- The learner reports its counters as totals since its process started, so the stale share is
  the latest stale count over the latest stale plus accepted count.
"""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime
from typing import Final

from mtg_ops.cloud import Cloud, MetricQuery, Statistic

SECONDS_PER_MINUTE: Final = 60.0


@dataclass(frozen=True)
class _ActorMetricNames:
    games_per_second: str = "GamesPerSecond"
    backlog_rows: str = "LearnerBacklogRows"
    throttled_seconds: str = "ThrottledSeconds"
    inference_p99: str = "InferenceLatencyP99"


@dataclass(frozen=True)
class _LearnerMetricNames:
    run_dimension: str = "RunId"
    stale_episodes: str = "StaleEpisodesDropped"
    accepted_episodes: str = "EpisodesAccepted"


ACTOR_METRICS: Final = _ActorMetricNames()
LEARNER_METRICS: Final = _LearnerMetricNames()


@dataclass(frozen=True)
class FleetMetrics:
    games_per_minute: float | None
    stale_episode_share: float | None
    learner_backlog_rows: float | None
    throttle_seconds: float | None
    inference_p99_ms: float | None


def _learner(name: str, run_id: str) -> MetricQuery:
    return MetricQuery(name, Statistic.MAXIMUM, ((LEARNER_METRICS.run_dimension, run_id),))


def fleet_metrics(
    cloud: Cloud, run_id: str, actor_processes: int, since: datetime, until: datetime
) -> FleetMetrics:
    def read(query: MetricQuery) -> float | None:
        return cloud.metric(query, since, until)

    rate = read(MetricQuery(ACTOR_METRICS.games_per_second, Statistic.AVERAGE))
    stale = read(_learner(LEARNER_METRICS.stale_episodes, run_id))
    accepted = read(_learner(LEARNER_METRICS.accepted_episodes, run_id))
    seen = None if stale is None or accepted is None else stale + accepted
    return FleetMetrics(
        games_per_minute=None if rate is None else rate * actor_processes * SECONDS_PER_MINUTE,
        stale_episode_share=None if seen is None or stale is None or seen == 0 else stale / seen,
        learner_backlog_rows=read(MetricQuery(ACTOR_METRICS.backlog_rows, Statistic.MAXIMUM)),
        throttle_seconds=read(MetricQuery(ACTOR_METRICS.throttled_seconds, Statistic.SUM)),
        inference_p99_ms=read(MetricQuery(ACTOR_METRICS.inference_p99, Statistic.MAXIMUM)),
    )
