"""The feed interleaves actors, so a backlog cannot starve the actors whose ids sort last."""

from pathlib import Path

from mtg_learner.cursor import ShardCursor
from mtg_learner.data import SEQUENCES_PER_START, Mode, ShardFeed
from mtg_learner.metrics import Counters
from mtg_learner.shards import LocalShardStore, ShardKey

DAY = "2026/12/19"
NEXT_DAY = "2026/12/20"
SHARDS_PER_ACTOR = 3
# Start times in milliseconds, one millisecond and then 14 minutes apart.
STARTS = {"sp1": 1_797_735_023_350, "sp7": 1_797_735_023_351, "sp-restarted": 1_797_735_877_561}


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


def test_actors_that_started_later_are_not_read_last(tmp_path: Path) -> None:
    for actor, started in STARTS.items():
        for closed in range(SHARDS_PER_ACTOR):
            _touch(tmp_path, ShardKey(DAY, actor, started * SEQUENCES_PER_START + closed))
    pending = _pending(tmp_path)
    closed_counts = [seq % SEQUENCES_PER_START for _, _, seq in pending]
    assert closed_counts == [0, 0, 0, 1, 1, 1, 2, 2, 2]
    assert [actor for _, actor, _ in pending[: len(STARTS)]] == ["sp-restarted", "sp1", "sp7"]


def test_a_restarted_actor_with_the_same_id_keeps_both_runs(tmp_path: Path) -> None:
    first, second = STARTS["sp1"], STARTS["sp-restarted"]
    keys = [ShardKey(DAY, "sp1", start * SEQUENCES_PER_START) for start in (second, first)]
    for key in keys:
        _touch(tmp_path, key)
    assert [seq for _, _, seq in _pending(tmp_path)] == sorted(key.seq for key in keys)
