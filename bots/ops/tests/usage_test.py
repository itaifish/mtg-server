import json
from datetime import timedelta

import pytest

from mtg_ops.cloud import InstanceRecord, Lifecycle
from mtg_ops.usage import Usage, build_usage, usage_entry
from tests.fakes import START


def test_usage_hours_start_at_the_later_of_step_start_and_launch() -> None:
    early = InstanceRecord(
        "i-1", "c8g.4xlarge", "us-east-2a", Lifecycle.SPOT, START - timedelta(hours=1)
    )
    late = InstanceRecord(
        "i-2", "c8g.4xlarge", "us-east-2a", Lifecycle.SPOT, START + timedelta(minutes=30)
    )
    end = START + timedelta(hours=2)
    entries = [usage_entry(record, START, end, 0.2) for record in (early, late)]
    assert [entry.hours for entry in entries] == [2.0, 1.5]
    usage = build_usage(entries, START, end)
    assert usage.dollars() == pytest.approx(0.7)
    assert Usage.from_dict(json.loads(usage.to_json())) == usage


def test_on_demand_gpu_uses_its_list_price() -> None:
    record = InstanceRecord("i-1", "g6.2xlarge", "us-east-2a", Lifecycle.ON_DEMAND, START)
    assert usage_entry(record, START, START + timedelta(hours=1), 0.3).price == 0.9776
    unknown = InstanceRecord("i-2", "p5.48xlarge", "us-east-2a", Lifecycle.ON_DEMAND, START)
    with pytest.raises(LookupError, match=r"p5\.48xlarge"):
        usage_entry(unknown, START, START, 0.3)
