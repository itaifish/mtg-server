import signal
from pathlib import Path

import pytest

from mtg_ops.cloud import GroupState
from mtg_ops.run_cli import interrupt_on_sigterm, main
from mtg_ops.stack import FLEETS, Fleet
from tests.fakes import FakeClock, FakeCloud


class NoGpuCapacityCloud(FakeCloud):
    """The GPU group never launches an instance, as when Spot has no capacity."""

    def describe_group(self, asg_name: str) -> GroupState:
        if asg_name == FLEETS[Fleet.GPU].asg_name:
            return GroupState(self.desired[asg_name], 0, ())
        return super().describe_group(asg_name)


def test_a_timed_out_wait_stops_everything(tmp_path: Path) -> None:
    cloud = NoGpuCapacityCloud(spend=0.0)
    lines: list[str] = []
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    code = main(argv, cloud=cloud, clock=FakeClock(), printer=lines.append)

    assert code == 1
    assert (
        "Timed out waiting for the groups to report healthy instances. Stopping everything."
        in lines
    )
    assert all(count == 0 for count in cloud.desired.values())
    assert cloud.run.is_idle
    assert not (tmp_path / "active.json").exists()


def test_sigterm_raises_ctrl_c() -> None:
    with pytest.raises(KeyboardInterrupt):
        interrupt_on_sigterm(signal.SIGTERM, None)
