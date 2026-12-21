import json
from pathlib import Path

import pytest

from mtg_ops.run_cli import main
from tests.fakes import START, FakeClock, FakeCloud, bench_uploads

BENCH_DAY = START.strftime("%Y-%m-%d")


class FailingSendCloud(FakeCloud):
    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        raise RuntimeError("Run Command is down")


def test_an_unexpected_error_stops_everything_and_still_raises(tmp_path: Path) -> None:
    cloud = FailingSendCloud(spend=0.0)
    lines: list[str] = []
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    with pytest.raises(RuntimeError, match="Run Command is down"):
        main(argv, cloud=cloud, clock=FakeClock(), printer=lines.append)

    assert "RuntimeError: Run Command is down. Stopping everything." in lines
    assert all(count == 0 for count in cloud.desired.values())
    assert cloud.live_nat_gateways == []
    assert cloud.addresses == set()


def test_the_gpu_host_uploads_are_saved_byte_for_byte_with_its_log(tmp_path: Path) -> None:
    files = ("g6.2xlarge-learner.json", "g6.2xlarge-infer.json")
    cloud = FakeCloud(spend=0.0, objects=bench_uploads(BENCH_DAY, "g6.2xlarge", *files))
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    main(argv, cloud=cloud, clock=FakeClock(), printer=lambda _: None)

    day = tmp_path / "bench" / BENCH_DAY
    assert {path.name for path in day.iterdir()} >= {*files, "g6.2xlarge-bench.log"}
    assert json.loads((day / files[0]).read_text()) == {"rows": []}
