import json
from pathlib import Path

from mtg_eval.report.manifest import load_unit_costs

from mtg_ops.u_cli import main
from tests.bench_fixtures import bench_files, sample_usage


def test_writes_u_json_and_reports_u_against_k1(tmp_path: Path) -> None:
    learner, infer, env = bench_files(tmp_path)
    usage = tmp_path / "usage.json"
    usage.write_text(sample_usage().to_json())
    out = tmp_path / "bench" / "u.json"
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
        str(out),
    ]
    assert main(argv, lines.append) == 0
    costs = load_unit_costs(out)
    assert any(f"U = ${costs.dollars_per_million_games():.2f}" in line for line in lines)
    assert any("at or below the K1 limit of $42" in line for line in lines)
    assert set(json.loads(out.read_text())) == {
        "decisions",
        "trained",
        "inferred",
        "core_games",
        "gpu_price",
        "core_price",
    }


def test_shards_add_the_observed_cost(tmp_path: Path) -> None:
    learner, infer, _ = bench_files(tmp_path)
    usage = tmp_path / "usage.json"
    usage.write_text(sample_usage().to_json())
    shards = Path(__file__).resolve().parents[2] / "contract" / "fixtures"
    lines: list[str] = []
    argv = [
        "--learner-bench",
        str(learner),
        "--infer-bench",
        str(infer),
        "--shards",
        str(shards / "selfplay.python.arrows"),
        "--usage",
        str(usage),
        "--out",
        str(tmp_path / "u.json"),
    ]
    assert main(argv, lines.append) == 0
    assert any(line.startswith("observed: $") for line in lines)
