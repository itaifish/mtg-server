"""`usage.json`: the instance-hours a step used and the price each instance ran at.

`run.py` writes it when a step finishes, before it scales the step's groups to zero, and `u.py`
reads it. Hours count from the later of the step start and the instance launch to the moment the
record is taken.
"""

from __future__ import annotations

import json
from collections.abc import Iterable
from dataclasses import asdict, dataclass
from datetime import datetime
from pathlib import Path
from typing import Any, Final

from mtg_ops.cloud import InstanceRecord, Lifecycle
from mtg_ops.stack import instance_spec

SECONDS_PER_HOUR: Final = 3600.0


@dataclass(frozen=True)
class UsageEntry:
    instance_id: str
    instance_type: str
    availability_zone: str
    lifecycle: str
    hours: float
    price: float


@dataclass(frozen=True)
class Usage:
    start: str
    end: str
    instances: tuple[UsageEntry, ...]

    def core_hours(self, instance_types: tuple[str, ...]) -> float:
        """Hours times vCPUs over every instance of the types."""
        return sum(
            entry.hours * instance_spec(entry.instance_type).vcpus
            for entry in self.instances
            if entry.instance_type in instance_types
        )

    def core_price(self, instance_types: tuple[str, ...]) -> float:
        """The price of one vCPU-hour, weighted over every instance of the types."""
        cores = self.core_hours(instance_types)
        if cores <= 0:
            raise LookupError(f"usage has no hours of {', '.join(instance_types)}")
        dollars = sum(
            entry.hours * entry.price
            for entry in self.instances
            if entry.instance_type in instance_types
        )
        return dollars / cores

    def mean_price(self, instance_type: str) -> float:
        """The hour-weighted price of every instance of the type."""
        entries = [entry for entry in self.instances if entry.instance_type == instance_type]
        hours = sum(entry.hours for entry in entries)
        if not entries or hours <= 0:
            raise LookupError(f"usage has no hours of {instance_type}")
        return sum(entry.hours * entry.price for entry in entries) / hours

    def dollars(self) -> float:
        return sum(entry.hours * entry.price for entry in self.instances)

    def to_json(self) -> str:
        raw = {
            "start": self.start,
            "end": self.end,
            "instances": [asdict(e) for e in self.instances],
        }
        return json.dumps(raw, indent=2)

    @classmethod
    def from_dict(cls, raw: dict[str, Any]) -> Usage:
        return cls(
            start=str(raw["start"]),
            end=str(raw["end"]),
            instances=tuple(
                UsageEntry(
                    instance_id=str(entry["instance_id"]),
                    instance_type=str(entry["instance_type"]),
                    availability_zone=str(entry["availability_zone"]),
                    lifecycle=str(entry["lifecycle"]),
                    hours=float(entry["hours"]),
                    price=float(entry["price"]),
                )
                for entry in raw["instances"]
            ),
        )

    @classmethod
    def load(cls, path: Path) -> Usage:
        loaded: dict[str, Any] = json.loads(path.read_text())
        return cls.from_dict(loaded)


def usage_entry(record: InstanceRecord, start: datetime, end: datetime, spot: float) -> UsageEntry:
    began = max(start, record.launch_time)
    hours = max(0.0, (end - began).total_seconds() / SECONDS_PER_HOUR)
    if record.lifecycle is Lifecycle.SPOT:
        price = spot
    else:
        price = instance_spec(record.instance_type).on_demand_price
    return UsageEntry(
        instance_id=record.instance_id,
        instance_type=record.instance_type,
        availability_zone=record.availability_zone,
        lifecycle=record.lifecycle.value,
        hours=hours,
        price=price,
    )


def build_usage(entries: Iterable[UsageEntry], start: datetime, end: datetime) -> Usage:
    return Usage(start.isoformat(), end.isoformat(), tuple(entries))
