"""The `Cloud` interface on boto3, with the operator's named profile."""

from __future__ import annotations

import json
import math
import statistics
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from datetime import datetime
from types import MappingProxyType
from typing import Any, Final

import boto3
from botocore.exceptions import ClientError

from mtg_ops.cloud import (
    AddressInUseError,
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
    Statistic,
)
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import STACK


@dataclass(frozen=True)
class _AwsNames:
    in_service: str = "InService"
    healthy: str = "Healthy"
    online: str = "Online"
    linux: str = "Linux/UNIX"
    shell_document: str = "AWS-RunShellScript"
    asg_tag_filter: str = "tag:aws:autoscaling:groupName"
    state_filter: str = "instance-state-name"
    instance_ids_filter: str = "InstanceIds"
    string_parameter: str = "String"
    maximum: str = "Maximum"
    metric_period_seconds: int = 300
    missing_object: str = "NoSuchKey"
    missing_image: str = "ImageNotFoundException"
    missing_invocation: str = "InvocationDoesNotExist"
    invalid_instance: str = "InvalidInstanceId"
    spot: str = "spot"
    default_route: str = "0.0.0.0/0"
    route_exists: str = "RouteAlreadyExists"
    missing_route: str = "InvalidRoute.NotFound"
    address_in_use: str = "InvalidIPAddress.InUse"
    vpc_domain: str = "vpc"
    public_connectivity: str = "public"
    elastic_ip_resource: str = "elastic-ip"
    nat_gateway_resource: str = "natgateway"
    missing_log_stream: str = "ResourceNotFoundException"
    seconds_per_minute: int = 60
    millis_per_second: int = 1000
    scaling_activities: int = 50


AWS: Final = _AwsNames()

# The share of instances above the base of 0 that the group buys On-Demand.
ON_DEMAND_PERCENT: Final = MappingProxyType({Purchase.SPOT: 0, Purchase.ON_DEMAND: 100})

# Words in the status message of a launch that EC2 Auto Scaling could not fill for lack of
# capacity.
CAPACITY_ERRORS: Final = (
    "InsufficientInstanceCapacity",
    "UnfulfillableCapacity",
    "MaxSpotInstanceCountExceeded",
)
FAILED_ACTIVITIES: Final = frozenset({"Failed", "Cancelled"})

# How the datapoints of a window combine when CloudWatch returns more than one.
COMBINE: Final[MappingProxyType[Statistic, Callable[[Sequence[float]], float]]] = MappingProxyType(
    {Statistic.MAXIMUM: max, Statistic.SUM: sum, Statistic.AVERAGE: statistics.fmean}
)

# The states in which EC2 bills the instance-hour, as the spend meter counts them.
BILLED_STATES: Final = ("pending", "running", "stopping", "shutting-down")


def _error_code(error: ClientError) -> str:
    return str(error.response.get("Error", {}).get("Code", ""))


class BotoCloud:
    def __init__(self, profile: str, region: str) -> None:
        self._session = boto3.Session(profile_name=profile, region_name=region)
        self._clients: dict[str, Any] = {}

    def _client(self, service: str) -> Any:  # noqa: ANN401
        if service not in self._clients:
            self._clients[service] = self._session.client(service)
        return self._clients[service]

    def get_run(self) -> RunConfig:
        response = self._client("ssm").get_parameter(Name=STACK.run_parameter)
        return RunConfig.from_json(str(response["Parameter"]["Value"]))

    def put_run(self, run: RunConfig) -> None:
        self._client("ssm").put_parameter(
            Name=STACK.run_parameter,
            Value=run.to_json(),
            Type=AWS.string_parameter,
            Overwrite=True,
        )

    def get_infer_endpoint(self) -> str:
        response = self._client("ssm").get_parameter(Name=STACK.infer_parameter)
        return str(response["Parameter"]["Value"])

    def set_desired(self, asg_name: str, desired: int) -> None:
        self._client("autoscaling").set_desired_capacity(
            AutoScalingGroupName=asg_name, DesiredCapacity=desired, HonorCooldown=False
        )

    def describe_group(self, asg_name: str) -> GroupState:
        response = self._client("autoscaling").describe_auto_scaling_groups(
            AutoScalingGroupNames=[asg_name]
        )
        groups = response["AutoScalingGroups"]
        if not groups:
            raise LookupError(f"Auto Scaling group {asg_name} does not exist")
        group = groups[0]
        instances = group.get("Instances", [])
        healthy = [
            instance
            for instance in instances
            if instance["LifecycleState"] == AWS.in_service
            and instance["HealthStatus"] == AWS.healthy
        ]
        return GroupState(
            desired=int(group["DesiredCapacity"]),
            healthy_in_service=len(healthy),
            instance_ids=tuple(str(instance["InstanceId"]) for instance in instances),
        )

    def purchase(self, asg_name: str) -> Purchase:
        response = self._client("autoscaling").describe_auto_scaling_groups(
            AutoScalingGroupNames=[asg_name]
        )
        groups = response["AutoScalingGroups"]
        if not groups:
            raise LookupError(f"Auto Scaling group {asg_name} does not exist")
        distribution = groups[0]["MixedInstancesPolicy"]["InstancesDistribution"]
        percent = int(distribution["OnDemandPercentageAboveBaseCapacity"])
        on_demand = percent == ON_DEMAND_PERCENT[Purchase.ON_DEMAND]
        return Purchase.ON_DEMAND if on_demand else Purchase.SPOT

    def set_purchase(self, asg_name: str, purchase: Purchase) -> None:
        self._client("autoscaling").update_auto_scaling_group(
            AutoScalingGroupName=asg_name,
            MixedInstancesPolicy={
                "InstancesDistribution": {
                    "OnDemandPercentageAboveBaseCapacity": ON_DEMAND_PERCENT[purchase]
                }
            },
        )

    def capacity_failures(self, asg_name: str, since: datetime) -> list[str]:
        response = self._client("autoscaling").describe_scaling_activities(
            AutoScalingGroupName=asg_name, MaxRecords=AWS.scaling_activities
        )
        messages = [
            str(activity.get("StatusMessage", ""))
            for activity in response["Activities"]
            if activity["StartTime"] >= since and activity["StatusCode"] in FAILED_ACTIVITIES
        ]
        return [
            message for message in messages if any(error in message for error in CAPACITY_ERRORS)
        ]

    def group_instances(self, asg_name: str) -> list[InstanceRecord]:
        paginator = self._client("ec2").get_paginator("describe_instances")
        filters = [
            {"Name": AWS.asg_tag_filter, "Values": [asg_name]},
            {"Name": AWS.state_filter, "Values": list(BILLED_STATES)},
        ]
        records: list[InstanceRecord] = []
        for page in paginator.paginate(Filters=filters):
            for reservation in page["Reservations"]:
                for instance in reservation["Instances"]:
                    lifecycle = (
                        Lifecycle.SPOT
                        if instance.get("InstanceLifecycle") == AWS.spot
                        else Lifecycle.ON_DEMAND
                    )
                    records.append(
                        InstanceRecord(
                            instance_id=str(instance["InstanceId"]),
                            instance_type=str(instance["InstanceType"]),
                            availability_zone=str(instance["Placement"]["AvailabilityZone"]),
                            lifecycle=lifecycle,
                            launch_time=instance["LaunchTime"],
                        )
                    )
        return records

    def estimated_spend(self, since: datetime, until: datetime) -> float | None:
        response = self._client("cloudwatch").get_metric_statistics(
            Namespace=STACK.spend_namespace,
            MetricName=STACK.spend_metric,
            StartTime=since,
            EndTime=until,
            Period=AWS.metric_period_seconds,
            Statistics=[AWS.maximum],
        )
        points = [float(point[AWS.maximum]) for point in response["Datapoints"]]
        return max(points) if points else None

    def metric(self, query: MetricQuery, since: datetime, until: datetime) -> float | None:
        minutes = math.ceil((until - since).total_seconds() / AWS.seconds_per_minute)
        response = self._client("cloudwatch").get_metric_statistics(
            Namespace=STACK.spend_namespace,
            MetricName=query.name,
            Dimensions=[{"Name": name, "Value": value} for name, value in query.dimensions],
            StartTime=since,
            EndTime=until,
            Period=max(1, minutes) * AWS.seconds_per_minute,
            Statistics=[query.statistic.value],
        )
        points = [float(point[query.statistic.value]) for point in response["Datapoints"]]
        return COMBINE[query.statistic](points) if points else None

    def spot_price(self, instance_type: str, availability_zone: str, at: datetime) -> float:
        response = self._client("ec2").describe_spot_price_history(
            InstanceTypes=[instance_type],
            AvailabilityZone=availability_zone,
            ProductDescriptions=[AWS.linux],
            StartTime=at,
            EndTime=at,
        )
        history = response["SpotPriceHistory"]
        if not history:
            raise LookupError(f"no Spot price for {instance_type} in {availability_zone}")
        return float(history[0]["SpotPrice"])

    def image_exists(self, repository: str, tag: str) -> bool:
        try:
            self._client("ecr").describe_images(
                repositoryName=repository, imageIds=[{"imageTag": tag}]
            )
        except ClientError as error:
            if _error_code(error) == AWS.missing_image:
                return False
            raise
        return True

    def read_object(self, key: str) -> bytes | None:
        try:
            response = self._client("s3").get_object(Bucket=STACK.bucket, Key=key)
        except ClientError as error:
            if _error_code(error) == AWS.missing_object:
                return None
            raise
        body: bytes = response["Body"].read()
        return body

    def list_keys(self, prefix: str) -> list[str]:
        pages = self._client("s3").get_paginator("list_objects_v2")
        return [
            str(item["Key"])
            for page in pages.paginate(Bucket=STACK.bucket, Prefix=prefix)
            for item in page.get("Contents", [])
        ]

    def put_object(self, key: str, body: bytes, data_tag: str) -> None:
        self._client("s3").put_object(
            Bucket=STACK.bucket,
            Key=key,
            Body=body,
            Tagging=f"{STACK.data_tag_key}={data_tag}",
        )

    def put_log_event(self, group: str, stream: str, message: str, at: datetime) -> None:
        logs = self._client("logs")
        event = {"timestamp": int(at.timestamp() * AWS.millis_per_second), "message": message}
        try:
            logs.put_log_events(logGroupName=group, logStreamName=stream, logEvents=[event])
        except ClientError as error:
            if _error_code(error) != AWS.missing_log_stream:
                raise
            logs.create_log_stream(logGroupName=group, logStreamName=stream)
            logs.put_log_events(logGroupName=group, logStreamName=stream, logEvents=[event])

    def online_instances(self, instance_ids: tuple[str, ...]) -> set[str]:
        if not instance_ids:
            return set()
        response = self._client("ssm").describe_instance_information(
            Filters=[{"Key": AWS.instance_ids_filter, "Values": list(instance_ids)}]
        )
        return {
            str(info["InstanceId"])
            for info in response["InstanceInformationList"]
            if info["PingStatus"] == AWS.online
        }

    def send_command(self, instance_id: str, script: str, timeout_seconds: int) -> str:
        try:
            response = self._client("ssm").send_command(
                InstanceIds=[instance_id],
                DocumentName=AWS.shell_document,
                Parameters={"commands": [script], "executionTimeout": [str(timeout_seconds)]},
            )
        except ClientError as error:
            if _error_code(error) == AWS.invalid_instance:
                raise InstanceGoneError(f"{instance_id}: {error}") from error
            raise
        return str(response["Command"]["CommandId"])

    def command_result(self, command_id: str, instance_id: str) -> CommandResult:
        try:
            response = self._client("ssm").get_command_invocation(
                CommandId=command_id, InstanceId=instance_id
            )
        except ClientError as error:
            if _error_code(error) == AWS.missing_invocation:
                return CommandResult(CommandStatus.PENDING, "", "")
            raise
        return CommandResult(
            status=CommandStatus(str(response["Status"])),
            stdout=str(response.get("StandardOutputContent", "")),
            stderr=str(response.get("StandardErrorContent", "")),
        )

    def get_network(self) -> Network:
        response = self._client("ssm").get_parameter(Name=STACK.network_parameter)
        raw = json.loads(str(response["Parameter"]["Value"]))
        return Network(
            public_subnet_id=str(raw["public_subnet_id"]),
            private_route_table_id=str(raw["private_route_table_id"]),
        )

    def nat_gateways(self) -> list[NatGatewayRecord]:
        paginator = self._client("ec2").get_paginator("describe_nat_gateways")
        records: list[NatGatewayRecord] = []
        for page in paginator.paginate(Filter=[_project_filter()]):
            for gateway in page["NatGateways"]:
                records.append(
                    NatGatewayRecord(str(gateway["NatGatewayId"]), NatState(str(gateway["State"])))
                )
        return records

    def create_nat_gateway(self, subnet_id: str, allocated_at: datetime) -> str:
        ec2 = self._client("ec2")
        address = ec2.allocate_address(
            Domain=AWS.vpc_domain,
            TagSpecifications=[
                _tags(
                    AWS.elastic_ip_resource,
                    {STACK.allocated_at_tag_key: allocated_at.isoformat()},
                )
            ],
        )
        allocation_id = str(address["AllocationId"])
        try:
            response = ec2.create_nat_gateway(
                SubnetId=subnet_id,
                AllocationId=allocation_id,
                ConnectivityType=AWS.public_connectivity,
                TagSpecifications=[_tags(AWS.nat_gateway_resource, {})],
            )
        except ClientError:
            ec2.release_address(AllocationId=allocation_id)
            raise
        return str(response["NatGateway"]["NatGatewayId"])

    def set_default_route(self, route_table_id: str, nat_gateway_id: str) -> None:
        ec2 = self._client("ec2")
        try:
            ec2.create_route(
                RouteTableId=route_table_id,
                DestinationCidrBlock=AWS.default_route,
                NatGatewayId=nat_gateway_id,
            )
        except ClientError as error:
            if _error_code(error) != AWS.route_exists:
                raise
            ec2.replace_route(
                RouteTableId=route_table_id,
                DestinationCidrBlock=AWS.default_route,
                NatGatewayId=nat_gateway_id,
            )

    def delete_default_route(self, route_table_id: str) -> None:
        try:
            self._client("ec2").delete_route(
                RouteTableId=route_table_id, DestinationCidrBlock=AWS.default_route
            )
        except ClientError as error:
            if _error_code(error) != AWS.missing_route:
                raise

    def delete_nat_gateway(self, nat_gateway_id: str) -> None:
        self._client("ec2").delete_nat_gateway(NatGatewayId=nat_gateway_id)

    def project_addresses(self) -> list[AddressRecord]:
        response = self._client("ec2").describe_addresses(Filters=[_project_filter()])
        return [
            AddressRecord(str(address["AllocationId"]), "AssociationId" in address)
            for address in response["Addresses"]
        ]

    def release_address(self, allocation_id: str) -> None:
        try:
            self._client("ec2").release_address(AllocationId=allocation_id)
        except ClientError as error:
            if _error_code(error) == AWS.address_in_use:
                raise AddressInUseError(f"Elastic IP {allocation_id} is still in use.") from error
            raise


def _project_filter() -> dict[str, Any]:
    return {"Name": f"tag:{STACK.project_tag_key}", "Values": [STACK.project_tag_value]}


def _tags(resource_type: str, extra: dict[str, str]) -> dict[str, Any]:
    """The project tag, which the reaper and the kill switch find the resource by, plus `extra`."""
    tags = {STACK.project_tag_key: STACK.project_tag_value, **extra}
    return {
        "ResourceType": resource_type,
        "Tags": [{"Key": key, "Value": value} for key, value in tags.items()],
    }
