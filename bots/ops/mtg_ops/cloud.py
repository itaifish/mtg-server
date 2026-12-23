"""Every AWS call run control makes, behind one interface so the step logic runs against fakes."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime
from enum import StrEnum
from typing import Protocol

from mtg_ops.run_config import RunConfig


class Lifecycle(StrEnum):
    SPOT = "spot"
    ON_DEMAND = "on-demand"


class Purchase(StrEnum):
    """How an Auto Scaling group buys the instances it launches next."""

    SPOT = "spot"
    ON_DEMAND = "on-demand"


class Statistic(StrEnum):
    MAXIMUM = "Maximum"
    AVERAGE = "Average"
    SUM = "Sum"


@dataclass(frozen=True)
class MetricQuery:
    """One CloudWatch metric in the `MtgBots` namespace, reduced to one value over a window."""

    name: str
    statistic: Statistic
    dimensions: tuple[tuple[str, str], ...] = ()


@dataclass(frozen=True)
class GroupState:
    desired: int
    healthy_in_service: int
    instance_ids: tuple[str, ...]


@dataclass(frozen=True)
class InstanceRecord:
    instance_id: str
    instance_type: str
    availability_zone: str
    lifecycle: Lifecycle
    launch_time: datetime


class CommandStatus(StrEnum):
    PENDING = "Pending"
    IN_PROGRESS = "InProgress"
    DELAYED = "Delayed"
    SUCCESS = "Success"
    CANCELLING = "Cancelling"
    CANCELLED = "Cancelled"
    TIMED_OUT = "TimedOut"
    FAILED = "Failed"

    @property
    def finished(self) -> bool:
        return self not in _RUNNING


_RUNNING = frozenset(
    {
        CommandStatus.PENDING,
        CommandStatus.IN_PROGRESS,
        CommandStatus.DELAYED,
        CommandStatus.CANCELLING,
    }
)


@dataclass(frozen=True)
class CommandResult:
    status: CommandStatus
    stdout: str
    stderr: str


@dataclass(frozen=True)
class Network:
    """The `/mtg-bots/exp1/network` parameter: where the run NAT gateway goes, and the route
    table whose default route points at it."""

    public_subnet_id: str
    private_route_table_id: str


class NatState(StrEnum):
    PENDING = "pending"
    AVAILABLE = "available"
    DELETING = "deleting"
    DELETED = "deleted"
    FAILED = "failed"

    @property
    def live(self) -> bool:
        """EC2 bills the gateway's hours in these states, and it can carry traffic."""
        return self in _LIVE_NAT


_LIVE_NAT = frozenset({NatState.PENDING, NatState.AVAILABLE})


@dataclass(frozen=True)
class NatGatewayRecord:
    nat_gateway_id: str
    state: NatState


@dataclass(frozen=True)
class AddressRecord:
    allocation_id: str
    associated: bool


class AddressInUseError(RuntimeError):
    """EC2 refused to release an Elastic IP because something still holds it."""


class InstanceGoneError(RuntimeError):
    """Run Command refused an instance that is stopping, terminated or no longer registered."""


class Cloud(Protocol):
    def get_run(self) -> RunConfig: ...

    def put_run(self, run: RunConfig) -> None: ...

    def get_infer_endpoint(self) -> str: ...

    def set_desired(self, asg_name: str, desired: int) -> None: ...

    def describe_group(self, asg_name: str) -> GroupState: ...

    def purchase(self, asg_name: str) -> Purchase:
        """Spot while the group launches no On-Demand instance above its base of 0."""
        ...

    def set_purchase(self, asg_name: str, purchase: Purchase) -> None:
        """Changes how the group buys new instances. On a group that has an instance, EC2 Auto
        Scaling replaces it to match, so callers change it only on an empty group."""
        ...

    def capacity_failures(self, asg_name: str, since: datetime) -> list[str]:
        """The status messages of launches since `since` that failed for lack of capacity."""
        ...

    def group_instances(self, asg_name: str) -> list[InstanceRecord]: ...

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        """The highest `MtgBots/EstimatedSpend` datapoint in the window, or None without one."""
        ...

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float: ...

    def image_exists(self, repository: str, tag: str) -> bool: ...

    def read_object(self, key: str) -> bytes | None:
        """The bytes of one object in the experiment bucket, or None when the key is absent."""
        ...

    def list_keys(self, prefix: str) -> list[str]:
        """Every key in the experiment bucket that starts with `prefix`."""
        ...

    def put_object(self, key: str, body: bytes, data_tag: str) -> None:
        """Writes one object to the experiment bucket with the `mtg-bots-data` tag."""
        ...

    def metric(self, query: MetricQuery, since: datetime, until: datetime) -> float | None:
        """The query's statistic over the whole window, or None without a datapoint."""
        ...

    def put_log_event(self, group: str, stream: str, message: str, at: datetime) -> None:
        """Appends one event to a log stream, and creates the stream when it is missing."""
        ...

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        """The instances whose SSM agent reports Online, so Run Command can reach them."""
        ...

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str: ...

    def command_result(self, command_id: str, instance_id: str) -> CommandResult: ...

    def get_network(self) -> Network: ...

    def nat_gateways(self) -> list[NatGatewayRecord]:
        """Every project NAT gateway EC2 still lists, deleted ones included."""
        ...

    def create_nat_gateway(self, subnet_id: str, allocated_at: datetime) -> str:
        """Allocates a project Elastic IP tagged with `allocated_at` and creates a NAT gateway on
        it. Returns the gateway id."""
        ...

    def set_default_route(self, route_table_id: str, nat_gateway_id: str) -> None:
        """Points `0.0.0.0/0` at the gateway, replacing a route that is already there."""
        ...

    def delete_default_route(self, route_table_id: str) -> None:
        """Removes `0.0.0.0/0`. A route table without one is not an error."""
        ...

    def delete_nat_gateway(self, nat_gateway_id: str) -> None: ...

    def project_addresses(self) -> list[AddressRecord]:
        """Every project Elastic IP, and whether a NAT gateway or instance still holds it."""
        ...

    def release_address(self, allocation_id: str) -> None:
        """Raises `AddressInUseError` when EC2 still counts the address as associated."""
        ...
