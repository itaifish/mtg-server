"""The failure modes the toy gate looks for in each stage's actor and learner output.

Each check is a counter that must be zero, read from the EMF records, or a property of the
shard directory. A check reports the number it saw, so a failed gate shows how far off it was.
"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from enum import StrEnum
from pathlib import Path
from typing import Final

from mtg_toy.emf import Record, totals

# `mtg-bot` writes a shard to `<key>.partial` and renames it, so a leftover one is a write that a
# kill cut off.
PARTIAL_SUFFIX: Final = ".partial"


class ActorCount(StrEnum):
    ENV_FAULT = "EnvFault"
    ENCODER_OVERFLOWS = "EncoderOverflows"
    REFUSALS = "Refusals"
    ACTOR_BUGS = "ActorBugs"
    BOT_FAILURES = "BotFailures"
    UPLOAD_FAILURES = "UploadFailures"
    BC_UNMAPPABLE = "BcUnmappable"
    EPISODES = "EpisodesWritten"


class LearnerCount(StrEnum):
    REJECTED_STAMP = "RejectedShardsStamp"
    REJECTED_SCHEMA = "RejectedShardsSchema"
    REJECTED_MODE = "RejectedShardsMode"
    REJECTED_CORRUPT = "RejectedShardsCorrupt"
    MALFORMED_KEYS = "MalformedShardKeys"
    STALE_EPISODES = "StaleEpisodesDropped"
    EPISODES = "EpisodesAccepted"


ACTOR_ZERO: Final = (
    ActorCount.ENV_FAULT,
    ActorCount.ENCODER_OVERFLOWS,
    ActorCount.REFUSALS,
    ActorCount.ACTOR_BUGS,
    ActorCount.BOT_FAILURES,
    ActorCount.UPLOAD_FAILURES,
)
LEARNER_ZERO: Final = (
    LearnerCount.REJECTED_STAMP,
    LearnerCount.REJECTED_SCHEMA,
    LearnerCount.REJECTED_MODE,
    LearnerCount.REJECTED_CORRUPT,
    LearnerCount.MALFORMED_KEYS,
)


@dataclass(frozen=True)
class Check:
    name: str
    passed: bool
    value: float
    limit: float

    def to_dict(self) -> dict[str, object]:
        return {"name": self.name, "passed": self.passed, "value": self.value, "limit": self.limit}


def zero_counts(records: Sequence[Record], names: Iterable[StrEnum]) -> list[Check]:
    summed = totals(records, (name.value for name in names))
    return [Check(name, count == 0, count, 0) for name, count in summed.items()]


def share_at_most(name: str, part: float, whole: float, limit: float) -> Check:
    """`part / whole` against `limit`. Nothing to share out passes."""
    share = part / whole if whole > 0 else 0.0
    return Check(name, share <= limit, share, limit)


def partial_files(root: Path) -> Check:
    count = sum(1 for _ in root.rglob(f"*{PARTIAL_SUFFIX}")) if root.exists() else 0
    return Check("PartialShardFiles", count == 0, count, 0)


def actor_checks(records: Sequence[Record], bc_drop_limit: float) -> list[Check]:
    """The actor counters that must be zero, and the share of cloning games the map dropped.
    Each unmappable game drops both of its episodes."""
    summed = totals(records, (ActorCount.BC_UNMAPPABLE.value, ActorCount.EPISODES.value))
    dropped = summed[ActorCount.BC_UNMAPPABLE.value]
    games = dropped + summed[ActorCount.EPISODES.value] / 2
    return [
        *zero_counts(records, ACTOR_ZERO),
        share_at_most("BcUnmappableGameShare", dropped, games, bc_drop_limit),
    ]


def learner_checks(records: Sequence[Record], stale_limit: float) -> list[Check]:
    """The learner's rejection counters, and the share of episodes it dropped for lag. `records`
    holds one `emf.final` record per learner process."""
    summed = totals(records, (LearnerCount.STALE_EPISODES.value, LearnerCount.EPISODES.value))
    stale = summed[LearnerCount.STALE_EPISODES.value]
    return [
        *zero_counts(records, LEARNER_ZERO),
        share_at_most(
            "StaleEpisodeShare", stale, stale + summed[LearnerCount.EPISODES.value], stale_limit
        ),
    ]
