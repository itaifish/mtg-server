from collections.abc import Iterable
from dataclasses import dataclass, field

import pytest

from mtg_learner.s3_store import S3Location, S3ShardStore

BUCKET = "mtg-bots-990343867959-us-east-2"
PREFIX = "runs/r1/shards/"


@dataclass
class FakeObjects:
    objects: dict[str, bytes]
    listed: list[tuple[str, str | None]] = field(default_factory=list)

    def keys(self, bucket: str, prefix: str, start_after: str | None) -> Iterable[str]:
        assert bucket == BUCKET
        self.listed.append((prefix, start_after))
        return [
            key
            for key in sorted(self.objects)
            if key.startswith(prefix) and (start_after is None or key > start_after)
        ]

    def get(self, bucket: str, key: str) -> bytes:
        assert bucket == BUCKET
        return self.objects[key]


def test_keys_are_relative_to_the_prefix_and_start_at_the_day() -> None:
    objects = FakeObjects(
        {
            f"{PREFIX}2026/12/18/a-0.arrows": b"old",
            f"{PREFIX}2026/12/19/a-1.arrows": b"new",
            f"{PREFIX}2026/12/19/a-2.arrows.partial": b"partial",
        }
    )
    store = S3ShardStore(S3Location.parse(f"s3://{BUCKET}/{PREFIX}"), objects)
    assert list(store.list_keys(None)) == ["2026/12/18/a-0.arrows", "2026/12/19/a-1.arrows"]
    assert list(store.list_keys("2026/12/19")) == ["2026/12/19/a-1.arrows"]
    assert objects.listed[-1] == (PREFIX, f"{PREFIX}2026/12/19")
    assert store.read("2026/12/19/a-1.arrows") == b"new"


def test_locations_need_the_s3_scheme_and_gain_a_trailing_slash() -> None:
    assert S3Location.parse(f"s3://{BUCKET}/runs/r1/shards") == S3Location(BUCKET, PREFIX)
    with pytest.raises(ValueError, match="s3://"):
        S3Location.parse("/var/lib/mtg-bots")
