"""Learner counters and CloudWatch embedded metric format lines.

CloudWatch Logs turns each printed EMF line into metrics in namespace `MtgBots`
(https://docs.aws.amazon.com/AmazonCloudWatch/latest/monitoring/CloudWatch_Embedded_Metric_Format_Specification.html).
"""

from __future__ import annotations

import json
import sys
import time
from collections import Counter
from dataclasses import dataclass, field
from enum import StrEnum
from typing import TextIO

NAMESPACE = "MtgBots"
RUN_DIMENSION = "RunId"
MILLIS_PER_SECOND = 1000


class Count(StrEnum):
    REJECTED_STAMP = "RejectedShardsStamp"
    REJECTED_SCHEMA = "RejectedShardsSchema"
    REJECTED_MODE = "RejectedShardsMode"
    REJECTED_CORRUPT = "RejectedShardsCorrupt"
    MALFORMED_KEYS = "MalformedShardKeys"
    SHARDS = "ShardsConsumed"
    EPISODES = "EpisodesAccepted"
    DECISIONS = "DecisionsAccepted"
    STALE_EPISODES = "StaleEpisodesDropped"
    STALE_DECISIONS = "StaleDecisionsDropped"
    GAMES = "GamesAccepted"


@dataclass
class Counters:
    values: Counter[str] = field(default_factory=Counter)

    def add(self, name: Count, amount: int = 1) -> None:
        self.values[name.value] += amount

    def get(self, name: Count) -> int:
        return self.values[name.value]


@dataclass
class EmfSink:
    run_id: str
    stream: TextIO = field(default_factory=lambda: sys.stdout)

    def emit(self, values: dict[str, float]) -> None:
        record = {
            "_aws": {
                "Timestamp": int(time.time() * MILLIS_PER_SECOND),
                "CloudWatchMetrics": [
                    {
                        "Namespace": NAMESPACE,
                        "Dimensions": [[RUN_DIMENSION]],
                        "Metrics": [{"Name": name} for name in sorted(values)],
                    }
                ],
            },
            RUN_DIMENSION: self.run_id,
            **values,
        }
        self.stream.write(json.dumps(record) + "\n")
        self.stream.flush()
