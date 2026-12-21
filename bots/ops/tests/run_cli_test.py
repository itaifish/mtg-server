from pathlib import Path

import pytest

from mtg_ops.run_cli import main
from tests.fakes import FakeClock, FakeCloud


def test_offline_dry_run_prints_every_call_and_writes_nothing(tmp_path: Path) -> None:
    lines: list[str] = []
    argv = [
        "--state-dir",
        str(tmp_path),
        "--dry-run",
        "--offline",
        "--assume-spend",
        "40",
        "start",
        "4",
        "--image-tag",
        "abc1234",
        "--yes",
    ]
    assert main(argv, clock=FakeClock(), printer=lines.append) == 0
    text = "\n".join(lines)
    assert "aws read: cloudwatch get-metric-statistics" in text
    assert "aws read: s3api get-object" in text
    assert "aws write (skipped): ssm put-parameter --name /mtg-bots/exp1/run" in text
    assert "aws write (skipped): autoscaling set-desired-capacity" in text
    assert "local write (skipped)" in text
    assert list(tmp_path.iterdir()) == []


def test_offline_needs_dry_run(tmp_path: Path) -> None:
    with pytest.raises(SystemExit, match="--offline needs --dry-run"):
        main(["--state-dir", str(tmp_path), "--offline", "plan"])


class InterruptingClock(FakeClock):
    """Ctrl-C arrives once, during the first sleep."""

    def __init__(self) -> None:
        super().__init__()
        self.interrupted = False

    def sleep(self, seconds: float) -> None:
        if not self.interrupted:
            self.interrupted = True
            raise KeyboardInterrupt
        super().sleep(seconds)


def test_ctrl_c_stops_everything(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    lines: list[str] = []
    argv = ["--state-dir", str(tmp_path), "start", "3", "--image-tag", "t", "--yes"]
    assert main(argv, cloud=cloud, clock=FakeClock(), printer=lines.append) == 0
    code = main(["--state-dir", str(tmp_path), "watch"], cloud, InterruptingClock(), lines.append)
    assert code == 1
    assert "Interrupted. Stopping everything." in lines
    assert all(count == 0 for count in cloud.desired.values())
    assert cloud.run.is_idle
    assert cloud.live_nat_gateways == []
    assert cloud.addresses == set()


def test_plan_needs_no_aws_profile(tmp_path: Path) -> None:
    lines: list[str] = []
    argv = ["--profile", "no-such-profile", "--state-dir", str(tmp_path), "plan"]
    assert main(argv, clock=FakeClock(), printer=lines.append) == 0
    assert any("$ 31.70" in line for line in lines)
