"""The benchmark writes its JSON, and PPO learns the toy task on CPU end to end."""

import json
from pathlib import Path

import torch

from mtg_learner.bench import BenchOptions, run_bench
from mtg_learner.smoke import SmokeOptions, run_smoke

CPU = torch.device("cpu")
WIN_RATE_GAIN = 0.30


def test_the_benchmark_writes_one_row_per_case(tmp_path: Path) -> None:
    options = BenchOptions(
        tmp_path, "test-host", 0.2, batches=(8,), compile_settings=(False,), bf16=False
    )
    report, path = run_bench(options, [], CPU)
    assert len(report.rows) == 1 and report.rows[0].decisions_per_second > 0
    assert json.loads(path.read_text())["instance"] == "test-host"
    assert path.parent.parent.name == "bench"


def test_ppo_beats_the_random_policy_on_the_toy_task(tmp_path: Path) -> None:
    options = SmokeOptions(
        work_dir=tmp_path,
        tiny=True,
        rounds=10,
        games_per_round=1024,
        eval_games=1000,
        bc_games=1024,
    )
    report = run_smoke(options, CPU)
    assert report.final_win_rate >= report.random_win_rate + WIN_RATE_GAIN
    assert report.updates == options.rounds
