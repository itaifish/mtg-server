"""One progress record of a training step: a line of `runs/<run>/progress.jsonl` and an EMF set.

A field is null when its source had no data in the window, such as the stale share before the
learner has read a shard.
"""

from __future__ import annotations

import json
from dataclasses import asdict, dataclass
from datetime import datetime
from types import MappingProxyType
from typing import Any, Final

from mtg_ops.ladder_fit import PoolElo
from mtg_ops.progress_metrics import LEARNER_METRICS, FleetMetrics
from mtg_ops.stack import STACK

MILLIS_PER_SECOND: Final = 1000

# The EMF metric for each numeric field. The progress metrics carry the `RunId` dimension, so
# they never mix with the actors' metrics of the same meaning, which carry none.
EMF_METRICS: Final = MappingProxyType(
    {
        "learner_update": ("ProgressLearnerUpdate", "Count"),
        "games_consumed": ("ProgressGamesConsumed", "Count"),
        "decisions_consumed": ("ProgressDecisionsConsumed", "Count"),
        "games_per_minute": ("ProgressGamesPerMinute", "Count"),
        "stale_episode_share": ("ProgressStaleEpisodeShare", "None"),
        "learner_backlog_rows": ("ProgressLearnerBacklogRows", "Count"),
        "throttle_seconds": ("ProgressThrottleSeconds", "Seconds"),
        "inference_p99_ms": ("ProgressInferenceP99", "Milliseconds"),
        "spend_usd": ("ProgressSpend", "None"),
    }
)
POOL_ELO_METRIC: Final = "ProgressPoolElo"
SUMMARY_FIELDS: Final = (
    "learner_update",
    "games_consumed",
    "games_per_minute",
    "stale_episode_share",
    "learner_backlog_rows",
    "throttle_seconds",
    "inference_p99_ms",
    "spend_usd",
)


@dataclass(frozen=True)
class ProgressRecord:
    timestamp: datetime
    step: str
    run_id: str
    learner_update: int | None
    games_consumed: int | None
    decisions_consumed: int | None
    games_per_minute: float | None
    stale_episode_share: float | None
    learner_backlog_rows: float | None
    throttle_seconds: float | None
    inference_p99_ms: float | None
    spend_usd: float | None
    pool_elo: PoolElo | None

    @classmethod
    def build(
        cls,
        identity: tuple[datetime, str, str],
        learner: tuple[int, int, int] | None,
        fleet: FleetMetrics,
        spend: float | None,
        pool_elo: PoolElo | None,
    ) -> ProgressRecord:
        """`identity` is the time, step and run; `learner` the update, games and decisions."""
        timestamp, step, run_id = identity
        update, games, decisions = (None, None, None) if learner is None else learner
        return cls(
            timestamp,
            step,
            run_id,
            update,
            games,
            decisions,
            fleet.games_per_minute,
            fleet.stale_episode_share,
            fleet.learner_backlog_rows,
            fleet.throttle_seconds,
            fleet.inference_p99_ms,
            spend,
            pool_elo,
        )

    def to_dict(self) -> dict[str, Any]:
        raw = asdict(self)
        raw["timestamp"] = self.timestamp.isoformat()
        raw["pool_elo"] = None if self.pool_elo is None else asdict(self.pool_elo)
        return raw

    def to_json(self) -> str:
        return json.dumps(self.to_dict(), separators=(",", ":"))

    @classmethod
    def from_json(cls, text: str) -> ProgressRecord:
        raw: dict[str, Any] = json.loads(text)
        elo = raw.pop("pool_elo")
        raw["timestamp"] = datetime.fromisoformat(raw["timestamp"])
        return cls(**raw, pool_elo=None if elo is None else PoolElo(**elo))

    def summary(self) -> str:
        """One line for `run.py watch` and `run.py progress`."""
        values = self.to_dict()
        parts = [f"{name}={_text(values[name])}" for name in SUMMARY_FIELDS]
        elo = "none" if self.pool_elo is None else self.pool_elo.describe()
        return f"{self.timestamp.isoformat()} step {self.step} {self.run_id} " + " ".join(
            [*parts, f"pool_elo={elo}"]
        )

    def emf(self) -> str:
        """The record as a CloudWatch embedded metric format event in namespace `MtgBots`."""
        values = self.to_dict()
        present = {
            metric: (unit, float(values[field]))
            for field, (metric, unit) in EMF_METRICS.items()
            if values[field] is not None
        }
        if self.pool_elo is not None:
            present[POOL_ELO_METRIC] = ("None", self.pool_elo.elo)
        event: dict[str, Any] = {
            "_aws": {
                "Timestamp": int(self.timestamp.timestamp() * MILLIS_PER_SECOND),
                "CloudWatchMetrics": [
                    {
                        "Namespace": STACK.spend_namespace,
                        "Dimensions": [[LEARNER_METRICS.run_dimension]],
                        "Metrics": [
                            {"Name": name, "Unit": unit} for name, (unit, _) in present.items()
                        ],
                    }
                ],
            },
            LEARNER_METRICS.run_dimension: self.run_id,
            "Step": self.step,
        }
        event |= {name: value for name, (_, value) in present.items()}
        return json.dumps(event, separators=(",", ":"))


def _text(value: object) -> str:
    if value is None:
        return "none"
    if isinstance(value, float):
        return f"{value:.4g}"
    return str(value)
