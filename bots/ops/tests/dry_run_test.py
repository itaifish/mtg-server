from mtg_ops.cloud import CommandStatus
from mtg_ops.dry_run import DryRunCloud
from mtg_ops.run_config import RunConfig
from mtg_ops.stack import FLEETS, Fleet
from tests.fakes import START, FakeCloud

GPU = FLEETS[Fleet.GPU].asg_name


def test_writes_are_printed_and_never_reach_the_cloud() -> None:
    real = FakeCloud()
    lines: list[str] = []
    cloud = DryRunCloud(real, lines.append)
    cloud.put_run(RunConfig("exp1-bc", "t"))
    cloud.set_desired(GPU, 1)
    command = cloud.send_command("i-1", "echo hi", 60)
    assert real.calls == []
    assert real.run.is_idle
    assert all(line.startswith("aws write (skipped)") for line in lines)
    assert cloud.get_run().run_id == "exp1-bc"
    assert cloud.command_result(command, "i-1").status is CommandStatus.SUCCESS


def test_simulated_groups_report_healthy_and_online() -> None:
    cloud = DryRunCloud(FakeCloud(), lambda _: None)
    cloud.set_desired(GPU, 1)
    group = cloud.describe_group(GPU)
    assert group.healthy_in_service == 1
    assert cloud.online_instances(group.instance_ids) == set(group.instance_ids)
    assert cloud.get_infer_endpoint() != "none"


def test_reads_are_printed_and_served_by_the_real_cloud() -> None:
    lines: list[str] = []
    cloud = DryRunCloud(FakeCloud(spend=7.0), lines.append)
    assert cloud.estimated_spend(START, START) == 7.0
    assert lines[0].startswith("aws read: cloudwatch get-metric-statistics")
