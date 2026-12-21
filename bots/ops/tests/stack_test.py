import re
from pathlib import Path

from mtg_ops.stack import FLEETS, STACK, Repository

CONFIG = Path(__file__).resolve().parents[3] / "infra" / "lib" / "bots" / "experiment1-config.ts"


def _quoted(value: str) -> str:
    return f"'{value}'"


def test_names_match_the_cdk_config() -> None:
    text = CONFIG.read_text()
    expected = [
        STACK.account,
        STACK.region,
        STACK.run_parameter,
        STACK.infer_parameter,
        STACK.network_parameter,
        STACK.project_tag_key,
        STACK.project_tag_value,
        STACK.allocated_at_tag_key,
        STACK.spend_namespace,
        STACK.spend_metric,
        STACK.progress_log_group,
        STACK.data_tag_key,
        STACK.ladder_data_tag,
        STACK.progress_data_tag,
        *(repository.value for repository in Repository),
    ]
    for value in expected:
        assert _quoted(value) in text, value
    assert f"inferPort: {STACK.infer_port}," in text
    assert f"ACTOR_PROCESSES_PER_HOST = {STACK.actor_processes_per_host};" in text


def test_fleets_match_the_cdk_config() -> None:
    text = CONFIG.read_text()
    for spec in FLEETS.values():
        block = re.search(rf"asgName: '{re.escape(spec.asg_name)}',(.*?)\}}", text, re.S)
        assert block is not None, spec.asg_name
        types = ", ".join(_quoted(instance_type) for instance_type in spec.instance_types)
        assert f"instanceTypes: [{types}]," in block.group(1)
        assert f"maxCapacity: {spec.max_capacity}," in block.group(1)
