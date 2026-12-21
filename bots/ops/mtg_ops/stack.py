"""Names the MtgBotsExperiment1 stack defines, mirrored from `infra/lib/bots/experiment1-config.ts`.

`tests/stack_test.py` reads that file and fails when a value here no longer matches it.
"""

from dataclasses import dataclass
from enum import StrEnum
from types import MappingProxyType
from typing import Final


class Fleet(StrEnum):
    GPU = "gpu"
    BENCH_L40S = "benchL40s"
    ACTORS = "actors"


@dataclass(frozen=True)
class InstanceSpec:
    vcpus: int
    # The EC2 On-Demand Linux price in us-east-2, used only for an instance that runs without Spot.
    on_demand_price: float


INSTANCE_TYPES: Final = MappingProxyType(
    {
        "g6.2xlarge": InstanceSpec(8, 0.9776),
        "g5.2xlarge": InstanceSpec(8, 1.212),
        "g6.4xlarge": InstanceSpec(16, 1.3232),
        "g5.4xlarge": InstanceSpec(16, 1.624),
        "g6e.xlarge": InstanceSpec(4, 1.861),
        "g6e.2xlarge": InstanceSpec(8, 2.24208),
        "c8g.4xlarge": InstanceSpec(16, 0.63584),
    }
)


def instance_spec(instance_type: str) -> InstanceSpec:
    spec = INSTANCE_TYPES.get(instance_type)
    if spec is None:
        raise LookupError(f"no instance spec for {instance_type}")
    return spec


@dataclass(frozen=True)
class FleetSpec:
    asg_name: str
    # The types the group may launch. The instance a group starts can be any one of them.
    instance_types: tuple[str, ...]
    max_capacity: int


FLEETS: Final = MappingProxyType(
    {
        Fleet.GPU: FleetSpec(
            "mtg-bots-exp1-gpu", ("g6.2xlarge", "g5.2xlarge", "g6.4xlarge", "g5.4xlarge"), 1
        ),
        Fleet.BENCH_L40S: FleetSpec("mtg-bots-exp1-bench-l40s", ("g6e.xlarge", "g6e.2xlarge"), 1),
        Fleet.ACTORS: FleetSpec("mtg-bots-exp1-actors", ("c8g.4xlarge",), 2),
    }
)


class Repository(StrEnum):
    CPU = "mtg-bot-cpu"
    GPU = "mtg-bot-gpu"
    LEARNER = "mtg-learner"


@dataclass(frozen=True)
class StackNames:
    account: str = "990343867959"
    region: str = "us-east-2"
    profile: str = "mtg-admin"
    run_parameter: str = "/mtg-bots/exp1/run"
    infer_parameter: str = "/mtg-bots/exp1/infer-endpoint"
    network_parameter: str = "/mtg-bots/exp1/network"
    project_tag_key: str = "project"
    project_tag_value: str = "mtg-bots"
    allocated_at_tag_key: str = "mtg-bots-allocated-at"
    idle_run_id: str = "none"
    idle_endpoint: str = "none"
    spend_namespace: str = "MtgBots"
    spend_metric: str = "EstimatedSpend"
    progress_log_group: str = "/mtg-bots/exp1/progress"
    data_tag_key: str = "mtg-bots-data"
    ladder_data_tag: str = "ladder"
    progress_data_tag: str = "progress"
    data_dir: str = "/var/lib/mtg-bots"
    infer_port: int = 50051
    actor_processes_per_host: int = 16

    @property
    def bucket(self) -> str:
        return f"mtg-bots-{self.account}-{self.region}"

    @property
    def registry(self) -> str:
        return f"{self.account}.dkr.ecr.{self.region}.amazonaws.com"


STACK: Final = StackNames()
