from pathlib import Path

import pytest
from mtg_contract.metadata import ShardMetadata
from mtg_contract.shard import ShardReader, write_shard

from mtg_eval.report.shards import SeatKey, count_shards, shard_paths
from mtg_eval.scores import Seat, SeatCell

FIXTURES = Path(__file__).resolve().parents[2] / "contract" / "fixtures"
SELFPLAY = FIXTURES / "selfplay.python.arrows"
CLONING = FIXTURES / "bc.python.arrows"


def test_counts_the_contract_fixtures() -> None:
    """The second self-play episode plays a list that is not a preset, so it has no seat-cell."""
    counts = count_shards([SELFPLAY, CLONING])
    storm_play = SeatKey(SeatCell(8, 22), Seat.PLAY)
    storm_mirror_draw = SeatKey(SeatCell(8, 8), Seat.DRAW)
    assert counts.shards == 2
    assert counts.decisions == 3 + 1 + 2
    assert counts.episodes == {storm_play: 1, storm_mirror_draw: 1}
    assert counts.turn_caps == {storm_play: 0, storm_mirror_draw: 0}
    assert (counts.sampled_episodes, counts.sampled_turn_caps) == (1, 1)
    assert counts.games == 3


def test_walks_the_dated_layout(tmp_path: Path) -> None:
    with SELFPLAY.open("rb") as source:
        reader = ShardReader(source)
        metadata: ShardMetadata = reader.metadata
        episodes = list(reader)
    day = tmp_path / "2026" / "12" / "19"
    day.mkdir(parents=True)
    for sequence in range(3):
        with (day / f"actor-{sequence}.arrows").open("wb") as sink:
            write_shard(sink, metadata, episodes)
    (day / "notes.txt").write_text("not a shard")
    assert len(shard_paths([tmp_path])) == 3
    counts = count_shards([tmp_path])
    assert counts.decisions == 12
    assert sum(counts.episodes.values()) == 3
    assert (counts.sampled_episodes, counts.sampled_turn_caps) == (3, 3)
    assert counts.games == 2, "the copies hold the same episodes, so the same games"


def test_rejects_a_shard_with_another_stamp(tmp_path: Path) -> None:
    data = bytearray(SELFPLAY.read_bytes())
    marker = b"encoder_version"
    at = data.find(marker)
    assert at >= 0
    data[at : at + len(marker)] = b"encoder_versioX"
    bad = tmp_path / "bad.arrows"
    bad.write_bytes(bytes(data))
    with pytest.raises(ValueError, match="encoder_version"):
        count_shards([bad])
