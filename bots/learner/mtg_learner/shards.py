"""Shard keys and the stores that list and read them.

Actors write `runs/<run-id>/shards/yyyy/MM/dd/<actor-id>-<seq>.arrows`. Keys here are relative
to the run's `shards/` directory.
"""

from __future__ import annotations

import re
from collections.abc import Iterable
from dataclasses import dataclass
from datetime import date, datetime, timedelta
from pathlib import Path
from typing import Protocol

SHARD_SUFFIX = ".arrows"
DAY_FORMAT = "%Y/%m/%d"
KEY_PATTERN = re.compile(
    r"^(?P<day>\d{4}/\d{2}/\d{2})/(?P<actor>[A-Za-z0-9._-]+)-(?P<seq>\d+)\.arrows$"
)


@dataclass(frozen=True, order=True)
class ShardKey:
    day: str
    actor_id: str
    seq: int

    @property
    def path(self) -> str:
        return f"{self.day}/{self.actor_id}-{self.seq}{SHARD_SUFFIX}"

    @classmethod
    def parse(cls, key: str) -> ShardKey | None:
        match = KEY_PATTERN.match(key)
        if match is None:
            return None
        return cls(match["day"], match["actor"], int(match["seq"]))


def parse_day(day: str) -> date:
    return datetime.strptime(day, DAY_FORMAT).date()


def day_before(day: str) -> str:
    return (parse_day(day) - timedelta(days=1)).strftime(DAY_FORMAT)


class ShardStore(Protocol):
    def list_keys(self, since_day: str | None) -> Iterable[str]:
        """Every shard key on or after `since_day`, or every key when it is None."""
        ...

    def read(self, key: str) -> bytes: ...


class LocalShardStore:
    """A directory laid out like the S3 prefix. Writers must create each file atomically."""

    def __init__(self, root: Path) -> None:
        self.root = root

    def list_keys(self, since_day: str | None) -> Iterable[str]:
        if not self.root.exists():
            return []
        keys = (path.relative_to(self.root).as_posix() for path in self.root.rglob("*"))
        return sorted(
            key
            for key in keys
            if key.endswith(SHARD_SUFFIX) and (since_day is None or key >= since_day)
        )

    def read(self, key: str) -> bytes:
        return (self.root / key).read_bytes()
