"""Teardown releases the Elastic IP only once EC2 has deleted the NAT gateway and freed it.

On attempt 8 of Step 2, `run.py` deleted the gateway and printed "Elastic IPs released: none",
because EC2 still listed the address as associated when `run.py` looked for free ones.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import pytest

from mtg_ops.cloud import AddressInUseError, AddressRecord, NatGatewayRecord, NatState
from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.ledger import Ledger
from mtg_ops.nat import NAT_TIMING, NatGateways
from mtg_ops.steps import StepId
from mtg_ops.waits import WaitTimeoutError
from tests.fakes import FakeClock, FakeCloud

GATEWAY = "nat-1"
ADDRESS = "eipalloc-1"
DELETING_POLLS = 3
ASSOCIATED_READS_AFTER_DELETE = 2
NEVER = 10_000


@dataclass
class SlowEc2(FakeCloud):
    """A deleted gateway reports `deleting` for `deleting_polls` reads. Its address stays
    associated until then, and for `associated_reads` address reads after the gateway reports
    `deleted`. A release refused while the address is in use counts in `refused`."""

    deleting_polls: int = DELETING_POLLS
    associated_reads: int = 0
    refuse_releases: int = 0
    refused: int = 0
    polls_left: int = 0
    reads_left: int = 0

    def delete_nat_gateway(self, nat_gateway_id: str) -> None:
        super().delete_nat_gateway(nat_gateway_id)
        self.polls_left = self.deleting_polls
        self.reads_left = self.associated_reads

    def nat_gateways(self) -> list[NatGatewayRecord]:
        records = [NatGatewayRecord(key, state) for key, state in self.nat_states.items()]
        for key, state in self.nat_states.items():
            if state is NatState.PENDING:
                self.nat_states[key] = NatState.AVAILABLE
            elif state is NatState.DELETING:
                if self.polls_left > 0:
                    self.polls_left -= 1
                else:
                    self.nat_states[key] = NatState.DELETED
        return records

    def held_addresses(self) -> set[str]:
        held = super().held_addresses()
        lagging = {
            self.nat_addresses[key]
            for key, state in self.nat_states.items()
            if state is NatState.DELETED and self.reads_left > 0
        }
        return held | lagging

    def project_addresses(self) -> list[AddressRecord]:
        records = super().project_addresses()
        if not super().held_addresses() and self.reads_left > 0:
            self.reads_left -= 1
        return records

    def release_address(self, allocation_id: str) -> None:
        if self.refused < self.refuse_releases:
            self.refused += 1
            raise AddressInUseError(f"Elastic IP {allocation_id} is still in use.")
        super().release_address(allocation_id)


def running(cloud: SlowEc2) -> SlowEc2:
    cloud.nat_states = {GATEWAY: NatState.AVAILABLE}
    cloud.nat_addresses = {GATEWAY: ADDRESS}
    cloud.addresses = {ADDRESS}
    return cloud


def teardown(cloud: SlowEc2) -> tuple[NatGateways, list[str]]:
    lines: list[str] = []
    return NatGateways(cloud, FakeClock(), lines.append), lines


def test_waits_for_a_slow_delete_then_releases_the_address() -> None:
    cloud = running(SlowEc2())
    nat, lines = teardown(cloud)

    nat.down()

    assert cloud.addresses == set()
    assert lines[-1] == f"NAT gateways deleted: {GATEWAY}. Elastic IPs released: {ADDRESS}."


def test_waits_for_the_address_to_be_free_after_the_gateway_is_deleted() -> None:
    cloud = running(SlowEc2(associated_reads=ASSOCIATED_READS_AFTER_DELETE))
    nat, lines = teardown(cloud)

    nat.down()

    assert cloud.addresses == set()
    assert f"release_address {ADDRESS}" in cloud.calls
    assert lines[-1] == f"NAT gateways deleted: {GATEWAY}. Elastic IPs released: {ADDRESS}."


def test_retries_a_release_that_ec2_refuses_while_the_address_is_in_use() -> None:
    cloud = running(SlowEc2(refuse_releases=1))
    nat, lines = teardown(cloud)

    nat.down()

    assert cloud.refused == 1
    assert cloud.addresses == set()
    assert lines[-1].endswith(f"Elastic IPs released: {ADDRESS}.")


def test_waits_for_a_gateway_that_an_earlier_stop_left_deleting() -> None:
    cloud = running(SlowEc2())
    cloud.nat_states = {GATEWAY: NatState.DELETING}
    cloud.polls_left = DELETING_POLLS
    nat, _ = teardown(cloud)

    nat.down()

    assert not any(call.startswith("delete_nat_gateway") for call in cloud.calls)
    assert cloud.addresses == set()


def test_a_gateway_that_never_finishes_deleting_times_out_and_names_the_address() -> None:
    cloud = running(SlowEc2(deleting_polls=NEVER))
    nat, lines = teardown(cloud)

    with pytest.raises(WaitTimeoutError, match=rf"NAT gateway {GATEWAY} to be deleted"):
        nat.down()

    assert cloud.addresses == {ADDRESS}
    assert lines[-1] == (
        f"NAT gateways deleted: {GATEWAY}. Elastic IPs released: none. "
        f"Elastic IPs still associated: {ADDRESS}."
    )


def test_an_address_that_stays_associated_times_out() -> None:
    cloud = running(SlowEc2(associated_reads=NEVER))
    clock = FakeClock()
    nat = NatGateways(cloud, clock, lambda _: None)

    with pytest.raises(WaitTimeoutError, match=rf"Elastic IPs {ADDRESS} to be free"):
        nat.down()

    assert cloud.addresses == {ADDRESS}
    assert clock.slept <= (
        NAT_TIMING.timeout_seconds + NAT_TIMING.release_timeout_seconds + NAT_TIMING.poll_seconds
    )


def test_stop_releases_the_address_and_hands_a_timeout_to_the_reaper(tmp_path: Path) -> None:
    released = running(SlowEc2(associated_reads=ASSOCIATED_READS_AFTER_DELETE))
    stuck = running(SlowEc2(deleting_polls=NEVER))
    lines: list[str] = []

    released_exit = Controller(released, Ledger(tmp_path / "a"), FakeClock(), lambda _: None).stop()
    stuck_exit = Controller(stuck, Ledger(tmp_path / "b"), FakeClock(), lines.append).stop()

    assert released_exit is Exit.OK
    assert released.addresses == set()
    assert stuck_exit is Exit.FAILED
    assert stuck.addresses == {ADDRESS}
    assert lines[-1].endswith("The NAT reaper Lambda deletes a leftover gateway and its address.")


def test_a_finished_step_releases_the_address_after_a_slow_delete(tmp_path: Path) -> None:
    cloud = SlowEc2(spend=0.0, associated_reads=ASSOCIATED_READS_AFTER_DELETE)
    control = Controller(cloud, Ledger(tmp_path), FakeClock(), lambda _: None)

    assert control.start(StartRequest(StepId.CLONE, "t", True)) is Exit.OK

    assert control.finish() is Exit.OK
    assert cloud.live_nat_gateways == []
    assert cloud.addresses == set()
