"""The Step 2 benchmarks name and price the instance type each group actually launched."""

import json
from datetime import timedelta
from pathlib import Path

import pytest

from mtg_ops.bench_scripts import bench_script
from mtg_ops.cloud import InstanceRecord, Lifecycle
from mtg_ops.control import Exit
from mtg_ops.stack import FLEETS, Fleet
from mtg_ops.steps import StepId
from mtg_ops.units import actor_counts_from_bench, unit_costs
from mtg_ops.usage import Usage, UsageEntry, usage_entry
from tests.bench_fixtures import bench_files, write_json
from tests.control_test import make, start
from tests.fakes import START, FakeCloud

DAY = "2026-12-21"
A10G = "g5.2xlarge"


def test_the_gpu_script_benches_the_type_the_host_launched_as() -> None:
    script, names = bench_script(Fleet.GPU, A10G, DAY, "abc1234")
    assert names == (f"{A10G}-learner.json", f"{A10G}-infer.json")
    assert f"bench --instance {A10G}" in script
    for name in names:
        assert f"--arg file {name} --arg type {A10G}" in script
        assert "content: (. + {instance_type: $type})" in script


def test_a_type_outside_the_group_list_is_refused() -> None:
    with pytest.raises(ValueError, match=r"does not launch g6\.xlarge"):
        bench_script(Fleet.GPU, "g6.xlarge", DAY, "abc1234")


def test_run_control_names_the_benchmarks_after_the_launched_type(tmp_path: Path) -> None:
    gpu = FLEETS[Fleet.GPU].asg_name
    cloud = FakeCloud(spend=1.0, launched_types={gpu: A10G})
    controller, _, lines = make(tmp_path, cloud)
    assert start(controller, StepId.BENCH) is Exit.FAILED
    script = cloud.scripts[f"i-{gpu}-0"]
    assert f"bench --instance {A10G}" in script
    assert f"gpu: i-{gpu}-0 is a {A10G}" in lines


def _retype(path: Path, instance_type: str) -> Path:
    raw = json.loads(path.read_text())
    raw["instance_type"] = instance_type
    return write_json(path, raw)


def _usage(*entries: UsageEntry) -> Usage:
    return Usage("a", "b", entries)


def test_u_prices_the_gpu_type_the_benchmarks_ran_on(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    _retype(learner, A10G)
    _retype(infer, A10G)
    usage = _usage(
        UsageEntry("i-g1", A10G, "us-east-2c", "spot", 1.0, 0.63),
        UsageEntry("i-l1", "g6e.xlarge", "us-east-2c", "spot", 1.0, 1.67),
        UsageEntry("i-a1", "c8g.4xlarge", "us-east-2c", "spot", 0.5, 0.16),
    )
    costs = unit_costs(learner, infer, actor_counts_from_bench(env), usage)
    assert costs.gpu_price == pytest.approx(0.63 * 1.1)
    assert costs.core_price == pytest.approx(0.16 * 1.1 / 16)


def test_u_refuses_learner_and_inference_files_from_different_types(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    _retype(infer, A10G)
    usage = _usage(UsageEntry("i-g1", "g6.2xlarge", "us-east-2c", "spot", 1.0, 0.5))
    with pytest.raises(ValueError, match=r"ran on g6\.2xlarge but .* ran on g5\.2xlarge"):
        unit_costs(learner, infer, actor_counts_from_bench(env), usage)


def test_u_refuses_a_benchmark_that_does_not_name_its_type(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    raw = json.loads(learner.read_text())
    del raw["instance_type"]
    write_json(learner, raw)
    usage = _usage(UsageEntry("i-g1", "g6.2xlarge", "us-east-2c", "spot", 1.0, 0.5))
    with pytest.raises(ValueError, match="does not name the instance type"):
        unit_costs(learner, infer, actor_counts_from_bench(env), usage)


@pytest.mark.parametrize(
    "instance_type", sorted({t for spec in FLEETS.values() for t in spec.instance_types})
)
def test_every_fleet_type_has_an_on_demand_price(instance_type: str) -> None:
    record = InstanceRecord("i-1", instance_type, "us-east-2c", Lifecycle.ON_DEMAND, START)
    entry = usage_entry(record, START, START + timedelta(hours=1), 0.0)
    assert entry.price > 0
