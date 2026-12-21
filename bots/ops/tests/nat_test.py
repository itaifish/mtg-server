from pathlib import Path

import pytest

from mtg_ops.cloud import GroupState, NatGatewayRecord, NatState
from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.ledger import Ledger
from mtg_ops.nat import NatGatewayFailedError, NatGateways
from mtg_ops.run_cli import main
from mtg_ops.stack import FLEETS, Fleet
from mtg_ops.steps import StepId
from tests.fakes import NETWORK, FakeClock, FakeCloud

GPU = FLEETS[Fleet.GPU].asg_name


def controller(tmp_path: Path, cloud: FakeCloud) -> Controller:
    return Controller(cloud, Ledger(tmp_path), FakeClock(), lambda _: None)


def assert_nothing_left(cloud: FakeCloud) -> None:
    assert all(count == 0 for count in cloud.desired.values())
    assert cloud.live_nat_gateways == []
    assert cloud.addresses == set()
    assert cloud.route is None


def test_up_routes_through_an_available_gateway_before_any_host_launches(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)

    assert controller(tmp_path, cloud).start(StartRequest(StepId.CLONE, "t", True)) is Exit.OK

    first_scale = next(i for i, call in enumerate(cloud.calls) if call.startswith("set_desired"))
    route = cloud.calls.index(f"set_default_route {NETWORK.private_route_table_id} nat-1")
    assert cloud.calls.index(f"create_nat_gateway {NETWORK.public_subnet_id}") < route
    assert route < first_scale
    assert cloud.nat_states == {"nat-1": NatState.AVAILABLE}


def test_up_reuses_a_live_gateway() -> None:
    cloud = FakeCloud(nat_states={"nat-9": NatState.AVAILABLE})

    assert NatGateways(cloud, FakeClock(), lambda _: None).up() == "nat-9"
    assert not any(call.startswith("create_nat_gateway") for call in cloud.calls)
    assert cloud.route == "nat-9"


class FailingNatCloud(FakeCloud):
    def nat_gateways(self) -> list[NatGatewayRecord]:
        return [NatGatewayRecord(key, NatState.FAILED) for key in self.nat_states]


def test_up_raises_on_a_failed_gateway() -> None:
    with pytest.raises(NatGatewayFailedError, match=r"NAT gateway nat-1 failed\."):
        NatGateways(FailingNatCloud(), FakeClock(), lambda _: None).up()


def test_a_finished_bench_step_removes_the_gateway(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)

    controller(tmp_path, cloud).start(StartRequest(StepId.BENCH, "t", True))

    assert_nothing_left(cloud)


def test_stop_removes_the_gateway_after_the_fleet_is_at_zero(tmp_path: Path) -> None:
    cloud = FakeCloud(spend=0.0)
    control = controller(tmp_path, cloud)
    control.start(StartRequest(StepId.CLONE, "t", True))
    cloud.calls.clear()

    assert control.stop() is Exit.OK

    last_scale = max(i for i, call in enumerate(cloud.calls) if call.startswith("set_desired"))
    assert last_scale < cloud.calls.index(f"delete_default_route {NETWORK.private_route_table_id}")
    assert_nothing_left(cloud)


class StuckInstancesCloud(FakeCloud):
    """Instances never terminate, so the drain wait times out."""

    def describe_group(self, asg_name: str) -> GroupState:
        return GroupState(self.desired[asg_name], 0, ("i-stuck",))


def test_stop_removes_the_gateway_when_the_drain_wait_times_out(tmp_path: Path) -> None:
    cloud = StuckInstancesCloud(spend=0.0)
    control = controller(tmp_path, cloud)
    NatGateways(cloud, FakeClock(), lambda _: None).up()

    assert control.stop() is Exit.FAILED

    assert cloud.live_nat_gateways == []
    assert cloud.addresses == set()


class NoGpuCapacityCloud(FakeCloud):
    def describe_group(self, asg_name: str) -> GroupState:
        if asg_name == GPU:
            return GroupState(self.desired[asg_name], 0, ())
        return super().describe_group(asg_name)


def test_a_timed_out_start_removes_the_gateway(tmp_path: Path) -> None:
    cloud = NoGpuCapacityCloud(spend=0.0)
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    assert main(argv, cloud=cloud, clock=FakeClock(), printer=lambda _: None) == 1

    assert_nothing_left(cloud)


def test_a_failed_gateway_stops_everything(tmp_path: Path) -> None:
    cloud = FailingNatCloud(spend=0.0)
    lines: list[str] = []
    argv = ["--state-dir", str(tmp_path), "start", "2", "--image-tag", "t", "--yes"]

    assert main(argv, cloud=cloud, clock=FakeClock(), printer=lines.append) == 1

    assert "NAT gateway nat-1 failed. Stopping everything." in lines
    assert all(count == 0 for count in cloud.desired.values())


def test_stop_with_no_gateway_still_removes_the_route(tmp_path: Path) -> None:
    cloud = FakeCloud(route="nat-old")

    assert controller(tmp_path, cloud).stop() is Exit.OK

    assert cloud.route is None


def test_dry_run_prints_the_gateway_calls(tmp_path: Path) -> None:
    lines: list[str] = []
    argv = ["--state-dir", str(tmp_path), "--dry-run", "--offline", "start", "3"]

    main([*argv, "--image-tag", "t", "--yes"], clock=FakeClock(), printer=lines.append)

    text = "\n".join(lines)
    assert "aws write (skipped): ec2 allocate-address --domain vpc" in text
    assert "--nat-gateway-id nat-dryrun" in text
