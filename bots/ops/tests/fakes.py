"""An in-memory stack and clock for the run control tests."""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta

from mtg_ops.cloud import CommandResult, CommandStatus, GroupState, InstanceRecord, Lifecycle
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import FLEETS, STACK, Fleet

START: datetime = datetime(2026, 12, 19, 12, 0, tzinfo=UTC)


class FakeClock:
    def __init__(self, start: datetime = START) -> None:
        self.current = start
        self.slept = 0.0

    def now(self) -> datetime:
        return self.current

    def sleep(self, seconds: float) -> None:
        self.slept += seconds
        self.current += timedelta(seconds=seconds)


@dataclass
class FakeCloud:
    """Groups reach their desired size at once. `calls` lists every write in order."""

    spend: float | None = 0.0
    spot: float = 0.5
    images: set[str] = field(default_factory=set)
    objects: dict[str, bytes] = field(default_factory=dict)
    command_output: dict[str, str] = field(default_factory=dict)
    command_status: CommandStatus = CommandStatus.SUCCESS
    run: RunConfig = field(default_factory=RunConfig.idle)
    endpoint: str = STACK.idle_endpoint
    desired: dict[str, int] = field(
        default_factory=lambda: {s.asg_name: 0 for s in FLEETS.values()}
    )
    calls: list[str] = field(default_factory=list)
    scripts: dict[str, str] = field(default_factory=dict)
    # The type a group launches, by group name. A group not listed launches its first type.
    launched_types: dict[str, str] = field(default_factory=dict)

    def get_run(self) -> RunConfig:
        return self.run

    def put_run(self, run: RunConfig) -> None:
        self.calls.append(f"put_run {run.run_id}")
        self.run = run

    def get_infer_endpoint(self) -> str:
        gpu = FLEETS[Fleet.GPU].asg_name
        return f"10.42.0.5:{STACK.infer_port}" if self.desired[gpu] > 0 else self.endpoint

    def set_desired(self, asg_name: str, desired: int) -> None:
        self.calls.append(f"set_desired {asg_name} {desired}")
        self.desired[asg_name] = desired

    def _ids(self, asg_name: str) -> tuple[str, ...]:
        return tuple(f"i-{asg_name}-{index}" for index in range(self.desired[asg_name]))

    def describe_group(self, asg_name: str) -> GroupState:
        ids = self._ids(asg_name)
        return GroupState(self.desired[asg_name], len(ids), ids)

    def group_instances(self, asg_name: str) -> list[InstanceRecord]:
        spec = next(spec for spec in FLEETS.values() if spec.asg_name == asg_name)
        instance_type = self.launched_types.get(asg_name, spec.instance_types[0])
        return [
            InstanceRecord(item, instance_type, "us-east-2a", Lifecycle.SPOT, START)
            for item in self._ids(asg_name)
        ]

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        return self.spend

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float:
        return self.spot

    def image_exists(self, repository: str, tag: str) -> bool:
        return f"{repository}:{tag}" in self.images

    def read_object(self, key: str) -> bytes | None:
        return self.objects.get(key)

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        return set(instance_ids)

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        self.calls.append(f"send_command {instance_id}")
        self.scripts[instance_id] = script
        return f"command-{instance_id}"

    def command_result(self, command_id: str, instance_id: str) -> CommandResult:
        return CommandResult(self.command_status, self.command_output.get(instance_id, ""), "")


def pointer(checkpoint_id: str) -> bytes:
    return json.dumps({"checkpoint_id": checkpoint_id, "policy_version": 1}).encode()


def manifest(games: int) -> bytes:
    return json.dumps({"games": games}).encode()
