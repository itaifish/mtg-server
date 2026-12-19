"""The feed interleaves actors, so a backlog cannot starve the actors whose ids sort last."""

from pathlib import Path

from mtg_learner.cursor import ShardCursor
from mtg_learner.data import Mode, ShardFeed
from mtg_learner.metrics import Counters
from mtg_learner.shards import LocalShardStore, ShardKey

DAY = "2026/12/19"
NEXT_DAY = "2026/12/20"
SHARDS_PER_ACTOR = 3


def _touch(root: Path, key: ShardKey) -> None:
    path = root / key.path
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"")


def _pending(root: Path) -> list[tuple[str, str, int]]:
    feed = ShardFeed(LocalShardStore(root), Mode.POLICY, Counters())
    return [(key.day, key.actor_id, key.seq) for key in feed.pending(ShardCursor(), set())]


def test_each_actor_shard_number_comes_before_the_next(tmp_path: Path) -> None:
    for actor in ("sp2", "sp-restarted", "sp1"):
        for seq in range(SHARDS_PER_ACTOR):
            _touch(tmp_path, ShardKey(DAY, actor, seq))
    pending = _pending(tmp_path)
    assert [seq for _, _, seq in pending] == [0, 0, 0, 1, 1, 1, 2, 2, 2]
    assert [actor for _, actor, seq in pending if seq == 0] == ["sp-restarted", "sp1", "sp2"]


def test_an_older_day_still_comes_first(tmp_path: Path) -> None:
    _touch(tmp_path, ShardKey(NEXT_DAY, "a", 0))
    _touch(tmp_path, ShardKey(DAY, "b", 7))
    assert _pending(tmp_path) == [(DAY, "b", 7), (NEXT_DAY, "a", 0)]
