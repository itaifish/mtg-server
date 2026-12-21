"""`--dry-run`: print every AWS call, run the reads, and skip the writes.

The skipped writes are simulated, so the step logic runs through to the end: a group that the run
would scale reports its instances healthy and online, and a command that it would send finishes
with no output.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime
from typing import Final

from mtg_ops.cloud import (
    AddressRecord,
    Cloud,
    CommandResult,
    CommandStatus,
    GroupState,
    InstanceRecord,
    MetricQuery,
    NatGatewayRecord,
    NatState,
    Network,
    Purchase,
)
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import FLEETS, STACK, Fleet


@dataclass(frozen=True)
class _DryRunText:
    read: str = "aws read"
    write: str = "aws write (skipped)"
    instance_prefix: str = "i-dryrun"
    command_prefix: str = "dryrun-command"
    nat_gateway_id: str = "nat-dryrun"


TEXT: Final = _DryRunText()

Printer = Callable[[str], None]


class DryRunCloud:
    def __init__(self, reads: Cloud, printer: Printer) -> None:
        self._reads = reads
        self._print = printer
        self._run: RunConfig | None = None
        self._desired: dict[str, int] = {}
        self._commands = 0
        self._nat_states: dict[str, NatState] = {}
        self._purchases: dict[str, Purchase] = {}

    def _read(self, call: str) -> None:
        self._print(f"{TEXT.read}: {call}")

    def _write(self, call: str) -> None:
        self._print(f"{TEXT.write}: {call}")

    def get_run(self) -> RunConfig:
        self._read(f"ssm get-parameter --name {STACK.run_parameter}")
        return self._run if self._run is not None else self._reads.get_run()

    def put_run(self, run: RunConfig) -> None:
        self._write(f"ssm put-parameter --name {STACK.run_parameter} --value '{run.to_json()}'")
        self._run = run

    def get_infer_endpoint(self) -> str:
        self._read(f"ssm get-parameter --name {STACK.infer_parameter}")
        if self._desired.get(FLEETS[Fleet.GPU].asg_name, 0) > 0:
            return f"{TEXT.instance_prefix}:{STACK.infer_port}"
        return self._reads.get_infer_endpoint()

    def set_desired(self, asg_name: str, desired: int) -> None:
        self._write(
            "autoscaling set-desired-capacity "
            f"--auto-scaling-group-name {asg_name} --desired-capacity {desired}"
        )
        self._desired[asg_name] = desired

    def describe_group(self, asg_name: str) -> GroupState:
        self._read(
            f"autoscaling describe-auto-scaling-groups --auto-scaling-group-names {asg_name}"
        )
        if asg_name not in self._desired:
            return self._reads.describe_group(asg_name)
        desired = self._desired[asg_name]
        ids = tuple(f"{TEXT.instance_prefix}-{asg_name}-{index}" for index in range(desired))
        return GroupState(desired, desired, ids)

    def group_instances(self, asg_name: str) -> list[InstanceRecord]:
        self._read(
            f"ec2 describe-instances --filters Name=tag:aws:autoscaling:groupName,Values={asg_name}"
        )
        return self._reads.group_instances(asg_name)

    def purchase(self, asg_name: str) -> Purchase:
        self._read(
            f"autoscaling describe-auto-scaling-groups --auto-scaling-group-names {asg_name}"
        )
        return self._purchases.get(asg_name) or self._reads.purchase(asg_name)

    def set_purchase(self, asg_name: str, purchase: Purchase) -> None:
        self._write(
            f"autoscaling update-auto-scaling-group --auto-scaling-group-name {asg_name} "
            f"--mixed-instances-policy InstancesDistribution={purchase}"
        )
        self._purchases[asg_name] = purchase

    def capacity_failures(self, asg_name: str, since: datetime) -> list[str]:
        self._read(f"autoscaling describe-scaling-activities --auto-scaling-group-name {asg_name}")
        return self._reads.capacity_failures(asg_name, since)

    def put_object(self, key: str, body: bytes, data_tag: str) -> None:
        self._write(
            f"s3api put-object --bucket {STACK.bucket} --key {key} "
            f"--tagging {STACK.data_tag_key}={data_tag} with {len(body)} bytes"
        )

    def metric(self, query: MetricQuery, since: datetime, until: datetime) -> float | None:
        self._read(
            f"cloudwatch get-metric-statistics --namespace {STACK.spend_namespace} "
            f"--metric-name {query.name} --statistics {query.statistic}"
        )
        return self._reads.metric(query, since, until)

    def put_log_event(self, group: str, stream: str, message: str, at: datetime) -> None:
        self._write(
            f"logs put-log-events --log-group-name {group} --log-stream-name {stream}: {message}"
        )

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        self._read(
            "cloudwatch get-metric-statistics "
            f"--namespace {STACK.spend_namespace} --metric-name {STACK.spend_metric} "
            f"--start-time {since.isoformat()} --end-time {until.isoformat()}"
        )
        return self._reads.estimated_spend(since, until)

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float:
        self._read(
            "ec2 describe-spot-price-history "
            f"--instance-types {instance_type} --availability-zone {availability_zone}"
        )
        return self._reads.spot_price(instance_type, availability_zone, at)

    def image_exists(self, repository: str, tag: str) -> bool:
        self._read(f"ecr describe-images --repository-name {repository} --image-ids imageTag={tag}")
        return self._reads.image_exists(repository, tag)

    def read_object(self, key: str) -> bytes | None:
        self._read(f"s3api get-object --bucket {STACK.bucket} --key {key}")
        return self._reads.read_object(key)

    def list_keys(self, prefix: str) -> list[str]:
        self._read(f"s3api list-objects-v2 --bucket {STACK.bucket} --prefix {prefix}")
        return self._reads.list_keys(prefix)

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        ids = ",".join(instance_ids)
        self._read(f"ssm describe-instance-information --filters Key=InstanceIds,Values={ids}")
        simulated = {item for item in instance_ids if item.startswith(TEXT.instance_prefix)}
        real = tuple(item for item in instance_ids if item not in simulated)
        return simulated | (self._reads.online_instances(real) if real else set())

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        self._write(
            f"ssm send-command --instance-ids {instance_id} --document-name AWS-RunShellScript "
            f"--timeout {timeout_seconds} with this script:\n{script}"
        )
        self._commands += 1
        return f"{TEXT.command_prefix}-{self._commands}"

    def command_result(self, command_id: str, instance_id: str) -> CommandResult:
        if command_id.startswith(TEXT.command_prefix):
            return CommandResult(CommandStatus.SUCCESS, "", "")
        self._read(
            f"ssm get-command-invocation --command-id {command_id} --instance-id {instance_id}"
        )
        return self._reads.command_result(command_id, instance_id)

    def get_network(self) -> Network:
        self._read(f"ssm get-parameter --name {STACK.network_parameter}")
        return self._reads.get_network()

    def nat_gateways(self) -> list[NatGatewayRecord]:
        self._read(
            f"ec2 describe-nat-gateways --filter Name=tag:{STACK.project_tag_key},"
            f"Values={STACK.project_tag_value}"
        )
        real = [
            gateway
            for gateway in self._reads.nat_gateways()
            if gateway.nat_gateway_id not in self._nat_states
        ]
        simulated = [NatGatewayRecord(key, state) for key, state in self._nat_states.items()]
        return real + simulated

    def create_nat_gateway(self, subnet_id: str, allocated_at: datetime) -> str:
        self._write(
            "ec2 allocate-address --domain vpc, then ec2 create-nat-gateway "
            f"--subnet-id {subnet_id} --allocation-id <the new address>"
        )
        self._nat_states[TEXT.nat_gateway_id] = NatState.AVAILABLE
        return TEXT.nat_gateway_id

    def set_default_route(self, route_table_id: str, nat_gateway_id: str) -> None:
        self._write(
            f"ec2 create-route --route-table-id {route_table_id} "
            f"--destination-cidr-block 0.0.0.0/0 --nat-gateway-id {nat_gateway_id}"
        )

    def delete_default_route(self, route_table_id: str) -> None:
        self._write(
            f"ec2 delete-route --route-table-id {route_table_id} --destination-cidr-block 0.0.0.0/0"
        )

    def delete_nat_gateway(self, nat_gateway_id: str) -> None:
        self._write(f"ec2 delete-nat-gateway --nat-gateway-id {nat_gateway_id}")
        self._nat_states[nat_gateway_id] = NatState.DELETED

    def project_addresses(self) -> list[AddressRecord]:
        self._read(
            f"ec2 describe-addresses --filters Name=tag:{STACK.project_tag_key},"
            f"Values={STACK.project_tag_value}"
        )
        # The dry run deletes its NAT gateways at once, so the addresses they held count as free.
        return [
            AddressRecord(address.allocation_id, associated=False)
            for address in self._reads.project_addresses()
        ]

    def release_address(self, allocation_id: str) -> None:
        self._write(f"ec2 release-address --allocation-id {allocation_id}")
