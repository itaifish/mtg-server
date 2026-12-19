from mtg_learner.cursor import SeqRanges, ShardCursor
from mtg_learner.shards import ShardKey

DAY = "2026/12/19"


def test_ranges_merge_out_of_order_arrivals_and_keep_gaps() -> None:
    ranges = SeqRanges()
    for seq in (3, 1, 2, 7, 5):
        ranges.add(seq)
    assert ranges.ranges == [(1, 3), (5, 5), (7, 7)]
    ranges.add(6)
    assert ranges.ranges == [(1, 3), (5, 7)]
    assert ranges.contains(2) and not ranges.contains(4) and not ranges.contains(0)


def test_the_cursor_tracks_each_actor_and_round_trips() -> None:
    cursor = ShardCursor()
    cursor.mark(ShardKey(DAY, "actor-a", 0))
    cursor.mark(ShardKey(DAY, "actor-b", 4))
    restored = ShardCursor.from_json(cursor.to_json())
    assert restored.consumed(ShardKey("2026/12/20", "actor-a", 0))
    assert not restored.consumed(ShardKey(DAY, "actor-a", 4))
    assert restored.consumed(ShardKey(DAY, "actor-b", 4))


def test_shard_keys_parse_actor_ids_with_dashes() -> None:
    key = ShardKey.parse(f"{DAY}/i-0abc-proc-3-17.arrows")
    assert key == ShardKey(DAY, "i-0abc-proc-3", 17)
    assert key is not None and key.path == f"{DAY}/i-0abc-proc-3-17.arrows"
    assert ShardKey.parse("2026-12-19/actor-1.arrows") is None
