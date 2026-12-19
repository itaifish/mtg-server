import json
from pathlib import Path

import pytest
from mtg_eval.report.manifest import load_unit_costs

from mtg_ops.units import (
    actor_counts_from_bench,
    actor_counts_from_shards,
    observed_dollars_per_million,
    u_json,
    unit_costs,
)
from mtg_ops.usage import Usage
from tests.bench_fixtures import bench_files, sample_usage, write_json

FIXTURES = Path(__file__).resolve().parents[2] / "contract" / "fixtures"


def test_units_from_the_step_2_benchmarks(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    costs = unit_costs(learner, infer, actor_counts_from_bench(env), sample_usage())
    assert costs.trained == 7500.0
    assert costs.inferred == 30000.0
    assert costs.decisions == pytest.approx(6_670_080 / (2 * 34560))
    assert costs.core_games == pytest.approx(34560 / (16 * 1800))
    assert costs.gpu_price == pytest.approx(0.44)
    assert costs.core_price == pytest.approx(0.16 * 1.1 / 16)


def test_u_by_hand(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    costs = unit_costs(learner, infer, actor_counts_from_bench(env), sample_usage())
    d = 6_670_080 / (2 * 34560)
    gpu = (2 * d / 7500 + 2 * d / 30000) / 3600 * 0.44
    cpu = 1 / (34560 / 28800) / 3600 * (0.176 / 16)
    assert costs.dollars_per_million_games() == pytest.approx(1e6 * (gpu + cpu))


def test_u_json_is_the_formats_schema_and_the_report_reads_it(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    costs = unit_costs(learner, infer, actor_counts_from_bench(env), sample_usage())
    path = tmp_path / "u.json"
    path.write_text(u_json(costs))
    raw = json.loads(path.read_text())
    assert set(raw) == {"decisions", "trained", "inferred", "core_games", "gpu_price", "core_price"}
    assert all(isinstance(value, float) for value in raw.values())
    assert load_unit_costs(path) == costs


def test_counts_games_and_decisions_in_shards() -> None:
    shards = [FIXTURES / "selfplay.python.arrows", FIXTURES / "bc.python.arrows"]
    counts = actor_counts_from_shards(shards, sample_usage(actor_hours=0.25))
    assert counts.games == 3
    assert counts.decisions == 6
    assert counts.core_seconds == pytest.approx(0.25 * 16 * 3600)


def test_observed_cost_prices_every_instance_hour() -> None:
    shards = [FIXTURES / "selfplay.python.arrows"]
    usage = sample_usage()
    counts = actor_counts_from_shards(shards, usage)
    expected = 1e6 * (1.0 * 0.40 + 0.5 * 0.16) * 1.1 / counts.games
    assert observed_dollars_per_million(counts, usage) == pytest.approx(expected)


def test_rejects_a_benchmark_with_no_rows(tmp_path: Path) -> None:
    learner, _, env = bench_files(tmp_path)
    empty = write_json(tmp_path / "empty.json", {"rows": []})
    with pytest.raises(ValueError, match="no benchmark rows"):
        unit_costs(learner, empty, actor_counts_from_bench(env), sample_usage())


def test_rejects_usage_without_the_gpu(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    usage = Usage("a", "b", sample_usage().instances[1:])
    with pytest.raises(LookupError, match=r"g6\.2xlarge"):
        unit_costs(learner, infer, actor_counts_from_bench(env), usage)


def test_a_bench_report_without_games_per_core_is_refused(tmp_path: Path) -> None:
    _, _, env = bench_files(tmp_path)
    raw = json.loads(env.read_text())
    raw["g_core"] = 0.0
    env.write_text(json.dumps(raw))
    with pytest.raises(ValueError, match="no games per core-second"):
        actor_counts_from_bench(env)
