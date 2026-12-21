"""The NAT gateway that gives the hosts in the private subnet outbound internet for a run.

The account keeps VPC Block Public Access in `block-ingress` mode in us-east-2, which drops
internet gateway traffic for instances with public addresses and allows traffic through a NAT
gateway. The gateway costs money every hour, so it exists only between the start of a step that
launches hosts and the moment the fleet is back at 0.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from datetime import timedelta
from typing import Final

from mtg_ops.clock import Clock
from mtg_ops.cloud import AddressInUseError, Cloud, NatState
from mtg_ops.waits import WaitTimeoutError


@dataclass(frozen=True)
class _NatTiming:
    poll_seconds: float = 15.0
    # EC2 takes 1 to 3 minutes to make a NAT gateway available and about 1 to delete it.
    timeout_seconds: float = 600.0
    # EC2 can list a NAT gateway as deleted while its Elastic IP is still associated, and
    # refuses to release the address until the association clears.
    release_timeout_seconds: float = 300.0


NAT_TIMING: Final = _NatTiming()

_GONE: Final = frozenset({NatState.DELETED, NatState.FAILED})
_NONE: Final = "none"


class NatGatewayFailedError(RuntimeError):
    pass


class NatGateways:
    def __init__(self, cloud: Cloud, clock: Clock, printer: Callable[[str], None]) -> None:
        self.cloud = cloud
        self.clock = clock
        self.say = printer

    def up(self) -> str:
        """Creates the gateway, or reuses a live one, waits until it is available and points the
        private default route at it."""
        network = self.cloud.get_network()
        live = [gateway for gateway in self.cloud.nat_gateways() if gateway.state.live]
        if live:
            gateway_id = live[0].nat_gateway_id
            self.say(f"Reusing NAT gateway {gateway_id}.")
        else:
            gateway_id = self.cloud.create_nat_gateway(network.public_subnet_id, self.clock.now())
            self.say(f"Created NAT gateway {gateway_id} in {network.public_subnet_id}.")
        self._wait_for(gateway_id, NatState.AVAILABLE)
        self.cloud.set_default_route(network.private_route_table_id, gateway_id)
        self.say(f"{network.private_route_table_id} sends 0.0.0.0/0 to {gateway_id}.")
        return gateway_id

    def down(self) -> None:
        """Removes the route, deletes every live gateway, waits until EC2 has deleted every
        gateway and freed its Elastic IP, then releases the project Elastic IPs.

        If a wait times out, it still releases the addresses that are free, names the ones that
        are not, and raises `WaitTimeoutError`. The NAT reaper Lambda releases the rest later.
        """
        network = self.cloud.get_network()
        self.cloud.delete_default_route(network.private_route_table_id)
        gateways = self.cloud.nat_gateways()
        live = [gateway.nat_gateway_id for gateway in gateways if gateway.state.live]
        for gateway_id in live:
            self.cloud.delete_nat_gateway(gateway_id)
        unfinished = [gateway.nat_gateway_id for gateway in gateways if gateway.state not in _GONE]
        timeout: WaitTimeoutError | None = None
        try:
            for gateway_id in unfinished:
                self._wait_for(gateway_id, NatState.DELETED)
        except WaitTimeoutError as error:
            timeout = error
        released, held = self._release_addresses(wait=timeout is None)
        report = (
            f"NAT gateways deleted: {_listed(live)}. Elastic IPs released: {_listed(released)}."
        )
        if held:
            report += f" Elastic IPs still associated: {_listed(held)}."
        self.say(report)
        if timeout is None and held:
            timeout = WaitTimeoutError(
                f"Timed out waiting for Elastic IPs {_listed(held)} to be free to release."
            )
        if timeout is not None:
            raise timeout

    def _release_addresses(self, wait: bool) -> tuple[list[str], list[str]]:
        """Releases every free project Elastic IP. With `wait`, polls until none is held or the
        release timeout passes. Returns the released and the still-held allocation ids."""
        deadline = self.clock.now() + timedelta(seconds=NAT_TIMING.release_timeout_seconds)
        released: list[str] = []
        while True:
            held: list[str] = []
            for address in self.cloud.project_addresses():
                if address.associated:
                    held.append(address.allocation_id)
                    continue
                try:
                    self.cloud.release_address(address.allocation_id)
                except AddressInUseError:
                    held.append(address.allocation_id)
                    continue
                released.append(address.allocation_id)
            if not held or not wait or self.clock.now() >= deadline:
                return released, held
            self.clock.sleep(NAT_TIMING.poll_seconds)

    def _wait_for(self, gateway_id: str, wanted: NatState) -> None:
        deadline = self.clock.now() + timedelta(seconds=NAT_TIMING.timeout_seconds)
        while True:
            states = {
                gateway.nat_gateway_id: gateway.state for gateway in self.cloud.nat_gateways()
            }
            state = states.get(gateway_id, NatState.DELETED)
            if state is wanted:
                return
            # A failed gateway bills nothing and EC2 removes it, so it counts as deleted.
            if state is NatState.FAILED and wanted is NatState.DELETED:
                return
            if state is NatState.FAILED:
                raise NatGatewayFailedError(f"NAT gateway {gateway_id} failed.")
            if self.clock.now() >= deadline:
                raise WaitTimeoutError(
                    f"Timed out waiting for NAT gateway {gateway_id} to be {wanted}."
                )
            self.clock.sleep(NAT_TIMING.poll_seconds)


def _listed(ids: list[str]) -> str:
    return ", ".join(ids) or _NONE
