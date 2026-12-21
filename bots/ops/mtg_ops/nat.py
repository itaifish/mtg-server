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
from mtg_ops.cloud import Cloud, NatState
from mtg_ops.waits import WaitTimeoutError


@dataclass(frozen=True)
class _NatTiming:
    poll_seconds: float = 15.0
    # EC2 takes 1 to 3 minutes to make a NAT gateway available and about 1 to delete it.
    timeout_seconds: float = 600.0


NAT_TIMING: Final = _NatTiming()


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
        """Removes the route, deletes every live gateway, waits for EC2 to finish, then releases
        the Elastic IPs the gateways held."""
        network = self.cloud.get_network()
        self.cloud.delete_default_route(network.private_route_table_id)
        live = [gateway for gateway in self.cloud.nat_gateways() if gateway.state.live]
        for gateway in live:
            self.cloud.delete_nat_gateway(gateway.nat_gateway_id)
        for gateway in live:
            self._wait_for(gateway.nat_gateway_id, NatState.DELETED)
        released = self.cloud.idle_addresses()
        for allocation_id in released:
            self.cloud.release_address(allocation_id)
        deleted = ", ".join(gateway.nat_gateway_id for gateway in live) or "none"
        addresses = ", ".join(released) or "none"
        self.say(f"NAT gateways deleted: {deleted}. Elastic IPs released: {addresses}.")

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
