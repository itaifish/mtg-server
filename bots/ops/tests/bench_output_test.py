import json
from pathlib import Path

import pytest

from mtg_ops.bench_scripts import bench_entries
from mtg_ops.run_cli import main
from mtg_ops.stack import FLEETS, Fleet
from tests.fakes import FakeClock, FakeCloud

GPU = FLEETS[Fleet.GPU].asg_name
LOG_LINE = json.dumps({"level": "info", "message": "actor finished", "games": 128})


def test_bench_entries_skips_container_log_lines() -> None:
    stdout = "\n".join(
        [
            LOG_LINE,
            "{not json",
            json.dumps({"file": "c8g.4xlarge-env.json", "content": {"g_core": 0.2}}),
        ]
    )

    assert bench_entries(stdout) == [("c8g.4xlarge-env.json", {"g_core": 0.2})]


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


def test_a_log_line_in_the_gpu_output_does_not_stop_the_bench(tmp_path: Path) -> None:
    files = ("g6.2xlarge-learner.json", "g6.2xlarge-infer.json")
    printed = [json.dumps({"file": name, "content": {"rows": []}}) for name in files]
    cloud = FakeCloud(spend=0.0, command_output={f"i-{GPU}-0": "\n".join([LOG_LINE, *printed])})
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    main(argv, cloud=cloud, clock=FakeClock(), printer=lambda _: None)

    saved = {path.name for path in (tmp_path / "bench").rglob("*.json")}
    assert set(files) <= saved
