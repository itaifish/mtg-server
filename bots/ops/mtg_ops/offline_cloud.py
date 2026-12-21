"""`--dry-run --offline`: the reads of a deployed stack at rest, for a dry run with no credentials.

The stack holds the idle run, every group is at zero, every image exists and the spend meter
reads the `--assume-spend` value. Checkpoint pointers name a placeholder checkpoint, so the steps
that warm-start from one print their full plan.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from datetime import datetime
from typing import Final

from mtg_ops.cloud import (
    AddressRecord,
    CommandResult,
    CommandStatus,
    GroupState,
    InstanceRecord,
    MetricQuery,
    NatGatewayRecord,
    Network,
    Purchase,
)
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import STACK


@dataclass(frozen=True)
class _OfflineValues:
    checkpoint_id: str = "offline-u00000000"
    policy_version: int = 0
    spot_price: float = 0.0
    subnet_id: str = "subnet-offline"
    route_table_id: str = "rtb-offline"


OFFLINE: Final = _OfflineValues()


class OfflineCloud:
    def __init__(self, spend: float) -> None:
        self._spend = spend

    def get_run(self) -> RunConfig:
        return RunConfig.idle()

    def put_run(self, run: RunConfig) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def get_infer_endpoint(self) -> str:
        return STACK.idle_endpoint

    def set_desired(self, asg_name: str, desired: int) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def describe_group(self, asg_name: str) -> GroupState:
        return GroupState(0, 0, ())

    def group_instances(self, asg_name: str) -> list[InstanceRecord]:
        return []

    def purchase(self, asg_name: str) -> Purchase:
        return Purchase.SPOT

    def set_purchase(self, asg_name: str, purchase: Purchase) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def capacity_failures(self, asg_name: str, since: datetime) -> list[str]:
        return []

    def put_object(self, key: str, body: bytes, data_tag: str) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def metric(self, query: MetricQuery, since: datetime, until: datetime) -> float | None:
        return None

    def put_log_event(self, group: str, stream: str, message: str, at: datetime) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        return self._spend

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float:
        return OFFLINE.spot_price

    def image_exists(self, repository: str, tag: str) -> bool:
        return True

    def read_object(self, key: str) -> bytes | None:
        pointer = {"checkpoint_id": OFFLINE.checkpoint_id, "policy_version": OFFLINE.policy_version}
        return json.dumps(pointer).encode()

    def list_keys(self, prefix: str) -> list[str]:
        return []

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        return set(instance_ids)

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        raise PermissionError("the offline cloud makes no writes")

    def command_result(self, command_id: str, instance_id: str) -> CommandResult:
        return CommandResult(CommandStatus.SUCCESS, "", "")

    def get_network(self) -> Network:
        return Network(OFFLINE.subnet_id, OFFLINE.route_table_id)

    def nat_gateways(self) -> list[NatGatewayRecord]:
        return []

    def create_nat_gateway(self, subnet_id: str, allocated_at: datetime) -> str:
        raise PermissionError("the offline cloud makes no writes")

    def set_default_route(self, route_table_id: str, nat_gateway_id: str) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def delete_default_route(self, route_table_id: str) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def delete_nat_gateway(self, nat_gateway_id: str) -> None:
        raise PermissionError("the offline cloud makes no writes")

    def project_addresses(self) -> list[AddressRecord]:
        return []

    def release_address(self, allocation_id: str) -> None:
        raise PermissionError("the offline cloud makes no writes")
