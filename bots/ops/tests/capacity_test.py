from pathlib import Path

from mtg_ops.capacity import CAPACITY_TIMING, GpuCapacity
from mtg_ops.cloud import Purchase
from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.ledger import Ledger
from mtg_ops.stack import FLEETS, Fleet
from mtg_ops.steps import StepId
from tests.fakes import FakeClock, FakeCloud

GPU = FLEETS[Fleet.GPU].asg_name
SPOT_FAILURE = "Could not launch Spot Instances. UnfulfillableCapacity - Unable to fulfill capacity"


def _controller(tmp_path: Path, cloud: FakeCloud) -> tuple[Controller, FakeClock, list[str]]:
    lines: list[str] = []
    clock = FakeClock()
    return Controller(cloud, Ledger(tmp_path), clock, lines.append), clock, lines


def _start_clone(controller: Controller) -> Exit:
    return controller.start(StartRequest(StepId.CLONE, "tag", yes=True))


def test_a_training_step_puts_the_gpu_group_back_on_spot_before_it_scales(tmp_path: Path) -> None:
    cloud = FakeCloud(purchases={GPU: Purchase.ON_DEMAND})
    controller, _, _ = _controller(tmp_path, cloud)
    assert _start_clone(controller) is Exit.OK
    assert cloud.calls.index(f"set_purchase {GPU} spot") < cloud.calls.index(f"set_desired {GPU} 1")


def test_a_spot_capacity_failure_falls_back_to_on_demand_at_once(tmp_path: Path) -> None:
    cloud = FakeCloud(no_spot={GPU}, failures={GPU: [SPOT_FAILURE]})
    controller, clock, lines = _controller(tmp_path, cloud)
    assert _start_clone(controller) is Exit.OK
    assert cloud.purchase(GPU) is Purchase.ON_DEMAND
    assert clock.slept < CAPACITY_TIMING.spot_wait_seconds
    assert any("switches to On-Demand: Could not launch Spot" in line for line in lines)


def test_without_a_failure_the_group_waits_for_spot_for_a_bounded_time(tmp_path: Path) -> None:
    cloud = FakeCloud(no_spot={GPU})
    controller, clock, lines = _controller(tmp_path, cloud)
    assert _start_clone(controller) is Exit.OK
    assert cloud.purchase(GPU) is Purchase.ON_DEMAND
    assert clock.slept >= CAPACITY_TIMING.spot_wait_seconds
    assert any("no Spot instance after 300 seconds" in line for line in lines)


def test_a_group_with_a_running_instance_is_never_switched() -> None:
    cloud = FakeCloud(failures={GPU: [SPOT_FAILURE]})
    cloud.desired[GPU] = 1
    capacity = GpuCapacity(cloud, FakeClock(), print)
    capacity.check()
    assert cloud.purchase(GPU) is Purchase.SPOT
    assert not any(call.startswith("set_purchase") for call in cloud.calls)


def test_a_spot_interruption_whose_replacement_cannot_launch_falls_back_in_watch(
    tmp_path: Path,
) -> None:
    cloud = FakeCloud()
    controller, clock, lines = _controller(tmp_path, cloud)
    assert _start_clone(controller) is Exit.OK
    cloud.no_spot.add(GPU)
    controller.capacity.check()
    clock.sleep(CAPACITY_TIMING.spot_wait_seconds)
    controller.capacity.check()
    assert cloud.purchase(GPU) is Purchase.ON_DEMAND
    assert cloud.describe_group(GPU).instance_ids
    assert any("switches to On-Demand" in line for line in lines)
