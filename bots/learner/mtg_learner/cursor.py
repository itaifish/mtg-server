"""Which shards the learner has consumed, kept as sequence ranges per actor.

An actor numbers its shards in order, but uploads can land out of order and an interrupted actor
can leave gaps. Ranges keep both cases exact, and the cursor stays small when every shard
arrives.
"""

from __future__ import annotations

import bisect
import json
from dataclasses import dataclass, field

from mtg_learner.shards import ShardKey

RANGES_KEY = "actors"


def _low(span: tuple[int, int]) -> int:
    return span[0]


@dataclass
class SeqRanges:
    """Disjoint inclusive ranges, sorted, with no two adjacent."""

    ranges: list[tuple[int, int]] = field(default_factory=list)

    def contains(self, seq: int) -> bool:
        index = bisect.bisect_right(self.ranges, seq, key=_low) - 1
        return index >= 0 and seq <= self.ranges[index][1]

    def add(self, seq: int) -> None:
        if self.contains(seq):
            return
        merged = [*self.ranges, (seq, seq)]
        merged.sort()
        out: list[tuple[int, int]] = []
        for low, high in merged:
            if out and low <= out[-1][1] + 1:
                out[-1] = (out[-1][0], max(out[-1][1], high))
            else:
                out.append((low, high))
        self.ranges = out


@dataclass
class ShardCursor:
    actors: dict[str, SeqRanges] = field(default_factory=dict)

    def consumed(self, key: ShardKey) -> bool:
        ranges = self.actors.get(key.actor_id)
        return ranges is not None and ranges.contains(key.seq)

    def mark(self, key: ShardKey) -> None:
        self.actors.setdefault(key.actor_id, SeqRanges()).add(key.seq)

    def copy(self) -> ShardCursor:
        return ShardCursor.from_json(self.to_json())

    def to_json(self) -> str:
        raw = {
            RANGES_KEY: {
                actor: [list(span) for span in ranges.ranges]
                for actor, ranges in sorted(self.actors.items())
            }
        }
        return json.dumps(raw, sort_keys=True)

    @classmethod
    def from_json(cls, text: str) -> ShardCursor:
        raw = json.loads(text)
        return cls(
            {
                actor: SeqRanges([(int(low), int(high)) for low, high in spans])
                for actor, spans in raw[RANGES_KEY].items()
            }
        )
