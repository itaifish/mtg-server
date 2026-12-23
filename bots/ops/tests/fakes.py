"""An in-memory stack and clock for the run control tests."""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta

from mtg_ops.bench_scripts import bench_prefix, log_output
from mtg_ops.cloud import (
    AddressRecord,
    CommandResult,
    CommandStatus,
    GroupState,
    InstanceGoneError,
    InstanceRecord,
    Lifecycle,
    MetricQuery,
    NatGatewayRecord,
    NatState,
    Network,
    Purchase,
)
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import FLEETS, STACK, Fleet

START: datetime = datetime(2026, 12, 19, 12, 0, tzinfo=UTC)
NETWORK = Network(public_subnet_id="subnet-public", private_route_table_id="rtb-private")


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
    # None means every repository has every tag.
    images: set[str] | None = None
    objects: dict[str, bytes] = field(default_factory=dict)
    command_status: CommandStatus = CommandStatus.SUCCESS
    command_stderr: str = ""
    run: RunConfig = field(default_factory=RunConfig.idle)
    endpoint: str = STACK.idle_endpoint
    desired: dict[str, int] = field(
        default_factory=lambda: {s.asg_name: 0 for s in FLEETS.values()}
    )
    calls: list[str] = field(default_factory=list)
    scripts: dict[str, str] = field(default_factory=dict)
    # The type a group launches, by group name. A group not listed launches its first type.
    launched_types: dict[str, str] = field(default_factory=dict)
    # NAT gateways by id. A new gateway reports pending once, then available. A deleted one
    # reports deleting once, then deleted.
    nat_states: dict[str, NatState] = field(default_factory=dict)
    # The Elastic IP each gateway holds, by gateway id.
    nat_addresses: dict[str, str] = field(default_factory=dict)
    addresses: set[str] = field(default_factory=set)
    route: str | None = None
    purchases: dict[str, Purchase] = field(default_factory=dict)
    # Groups that launch nothing while they buy Spot, as when Spot has no capacity.
    no_spot: set[str] = field(default_factory=set)
    failures: dict[str, list[str]] = field(default_factory=dict)
    metrics: dict[str, float] = field(default_factory=dict)
    tags: dict[str, str] = field(default_factory=dict)
    log_events: list[tuple[str, str, str]] = field(default_factory=list)
    results: dict[str, CommandStatus] = field(default_factory=dict)
    # Hosts that Run Command no longer reaches, and hosts it refuses outright.
    offline: set[str] = field(default_factory=set)
    gone: set[str] = field(default_factory=set)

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
        if asg_name in self.no_spot and self.purchase(asg_name) is Purchase.SPOT:
            return ()
        return tuple(f"i-{asg_name}-{index}" for index in range(self.desired[asg_name]))

    def purchase(self, asg_name: str) -> Purchase:
        return self.purchases.get(asg_name, Purchase.SPOT)

    def set_purchase(self, asg_name: str, purchase: Purchase) -> None:
        if self._ids(asg_name):
            raise AssertionError(f"{asg_name} would replace a running instance")
        self.calls.append(f"set_purchase {asg_name} {purchase}")
        self.purchases[asg_name] = purchase

    def capacity_failures(self, asg_name: str, since: datetime) -> list[str]:
        return self.failures.get(asg_name, [])

    def put_object(self, key: str, body: bytes, data_tag: str) -> None:
        self.objects[key] = body
        self.tags[key] = data_tag

    def metric(self, query: MetricQuery, since: datetime, until: datetime) -> float | None:
        return self.metrics.get(query.name)

    def put_log_event(self, group: str, stream: str, message: str, at: datetime) -> None:
        self.log_events.append((group, stream, message))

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
        return self.images is None or f"{repository}:{tag}" in self.images

    def read_object(self, key: str) -> bytes | None:
        return self.objects.get(key)

    def list_keys(self, prefix: str) -> list[str]:
        return sorted(key for key in self.objects if key.startswith(prefix))

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        return set(instance_ids) - self.offline

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        if instance_id in self.gone:
            raise InstanceGoneError(f"{instance_id} is not in a valid state")
        self.calls.append(f"send_command {instance_id}")
        self.scripts[instance_id] = script
        return f"command-{instance_id}"

    def command_result(self, command_id: str, instance_id: str) -> CommandResult:
        return CommandResult(
            self.results.get(command_id, self.command_status), "", self.command_stderr
        )

    def get_network(self) -> Network:
        return NETWORK

    def nat_gateways(self) -> list[NatGatewayRecord]:
        records = [NatGatewayRecord(key, state) for key, state in self.nat_states.items()]
        settled = {NatState.PENDING: NatState.AVAILABLE, NatState.DELETING: NatState.DELETED}
        self.nat_states = {key: settled.get(state, state) for key, state in self.nat_states.items()}
        return records

    def create_nat_gateway(self, subnet_id: str, allocated_at: datetime) -> str:
        gateway_id = f"nat-{len(self.nat_states) + 1}"
        allocation_id = f"eipalloc-{len(self.nat_states) + 1}"
        self.calls.append(f"create_nat_gateway {subnet_id}")
        self.addresses.add(allocation_id)
        self.nat_addresses[gateway_id] = allocation_id
        self.nat_states[gateway_id] = NatState.PENDING
        return gateway_id

    def set_default_route(self, route_table_id: str, nat_gateway_id: str) -> None:
        self.calls.append(f"set_default_route {route_table_id} {nat_gateway_id}")
        self.route = nat_gateway_id

    def delete_default_route(self, route_table_id: str) -> None:
        self.calls.append(f"delete_default_route {route_table_id}")
        self.route = None

    def delete_nat_gateway(self, nat_gateway_id: str) -> None:
        self.calls.append(f"delete_nat_gateway {nat_gateway_id}")
        self.nat_states[nat_gateway_id] = NatState.DELETING

    def held_addresses(self) -> set[str]:
        return {
            self.nat_addresses[key]
            for key, state in self.nat_states.items()
            if state is not NatState.DELETED
        }

    def project_addresses(self) -> list[AddressRecord]:
        held = self.held_addresses()
        return [AddressRecord(item, item in held) for item in sorted(self.addresses)]

    def release_address(self, allocation_id: str) -> None:
        self.calls.append(f"release_address {allocation_id}")
        self.addresses.discard(allocation_id)

    @property
    def live_nat_gateways(self) -> list[str]:
        return [key for key, state in self.nat_states.items() if state.live]


def bench_uploads(day: str, instance_type: str, *names: str) -> dict[str, bytes]:
    """The objects a host uploads after its benchmark writes `names`, with `{"rows": []}` in
    each."""
    prefix = bench_prefix(day, instance_type)
    uploads = {f"{prefix}{name}": json.dumps({"rows": []}).encode() for name in names}
    uploads[f"{prefix}{log_output(instance_type)}"] = b"docker login noise\n"
    return uploads


def pointer(checkpoint_id: str) -> bytes:
    return json.dumps({"checkpoint_id": checkpoint_id, "policy_version": 1}).encode()


def manifest(games: int, update: int = 1, decisions: int = 0) -> bytes:
    return json.dumps({"games": games, "policy_version": update, "decisions": decisions}).encode()
