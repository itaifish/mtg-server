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


class Cloud(Protocol):
    def get_run(self) -> RunConfig: ...

    def put_run(self, run: RunConfig) -> None: ...

    def get_infer_endpoint(self) -> str: ...

    def set_desired(self, asg_name: str, desired: int) -> None: ...

    def describe_group(self, asg_name: str) -> GroupState: ...

    def group_instances(self, asg_name: str) -> list[InstanceRecord]: ...

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        """The highest `MtgBots/EstimatedSpend` datapoint in the window, or None without one."""
        ...

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float: ...

    def image_exists(self, repository: str, tag: str) -> bool: ...

    def read_object(self, key: str) -> bytes | None:
        """The bytes of one object in the experiment bucket, or None when the key is absent."""
        ...

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        """The instances whose SSM agent reports Online, so Run Command can reach them."""
        ...

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str: ...

    def command_result(self, command_id: str, instance_id: str) -> CommandResult: ...
