from pathlib import Path

import pytest

from mtg_ops.replicates import MAIN_PLAN, MEASURED_U, replicate_plan
from mtg_ops.u_cli import main
from mtg_ops.units import UnitOptions, actor_counts_from_bench, unit_costs
from tests.bench_fixtures import bench_files, sample_usage


def test_a_given_gpu_price_replaces_the_usage_price_before_the_margin(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    options = UnitOptions(compiled=False, gpu_hourly=0.6437)
    costs = unit_costs(learner, infer, actor_counts_from_bench(env), sample_usage(), options)
    assert costs.trained == 7500.0
    assert costs.gpu_price == pytest.approx(0.6437 * 1.1)


def test_u_py_prints_the_band_and_takes_compile_and_the_spot_price(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    usage = tmp_path / "usage.json"
    usage.write_text(sample_usage().to_json())
    lines: list[str] = []
    argv = [
        "--learner-bench",
        str(learner),
        "--infer-bench",
        str(infer),
        "--actor-bench",
        str(env),
        "--usage",
        str(usage),
        "--out",
        str(tmp_path / "u.json"),
        "--compile",
        "off",
        "--gpu-price",
        "0.5",
    ]
    assert main(argv, lines.append) == 0
    assert any("T 7500/s" in line for line in lines)
    assert any("$0.5500/h" in line for line in lines)
    assert any(line.startswith("replicate plan: ") for line in lines)


@pytest.mark.parametrize(
    ("u", "replicates", "millions"),
    [(19.99, 3, 20), (20.0, 3, 20), (20.01, 2, 20), (27.0, 2, 20), (27.5, 2, 10), (42.0, 2, 10)],
)
def test_the_u_bands_pick_the_replicate_plan(u: float, replicates: int, millions: int) -> None:
    plan = replicate_plan(u)
    assert plan is not None
    assert (plan.replicates, plan.games_per_replicate) == (replicates, millions * 1_000_000)


def test_above_the_k1_limit_no_plan_applies() -> None:
    assert replicate_plan(42.01) is None


def test_the_measured_u_lands_in_the_two_by_twenty_million_band() -> None:
    assert replicate_plan(MEASURED_U) == MAIN_PLAN
    assert MAIN_PLAN is not None
    assert MAIN_PLAN.describe() == "$20 < U <= $27: R = 2 x 20M games"
