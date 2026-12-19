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
class FleetSpec:
    asg_name: str
    instance_type: str
    max_capacity: int
    vcpus: int


FLEETS: Final = MappingProxyType(
    {
        Fleet.GPU: FleetSpec("mtg-bots-exp1-gpu", "g6.2xlarge", 1, 8),
        Fleet.BENCH_L40S: FleetSpec("mtg-bots-exp1-bench-l40s", "g6e.xlarge", 1, 4),
        Fleet.ACTORS: FleetSpec("mtg-bots-exp1-actors", "c8g.4xlarge", 2, 16),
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
    idle_run_id: str = "none"
    idle_endpoint: str = "none"
    spend_namespace: str = "MtgBots"
    spend_metric: str = "EstimatedSpend"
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
