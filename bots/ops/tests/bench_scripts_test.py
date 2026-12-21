import shutil
import subprocess

import pytest

from mtg_ops.bench_scripts import bench_script
from mtg_ops.stack import FLEETS, Fleet

DAY = "2026-12-19"


@pytest.mark.parametrize("fleet", list(Fleet))
def test_scripts_parse_as_bash(fleet: Fleet) -> None:
    bash = shutil.which("bash")
    assert bash is not None
    script, _ = bench_script(fleet, FLEETS[fleet].instance_types[0], DAY, "abc1234")
    subprocess.run([bash, "-n"], input=script.encode(), check=True)


def test_actor_script_runs_bench_env_on_every_core() -> None:
    script, names = bench_script(Fleet.ACTORS, "c8g.4xlarge", DAY, "abc1234")
    assert names == ("c8g.4xlarge-env.json",)
    assert 'mtg-bot-cpu:$tag" bench-env --seconds 450 --threads 16' in script
    assert "--gpus" not in script


def test_gpu_script_benches_learner_and_inference_on_its_instance() -> None:
    script, names = bench_script(Fleet.BENCH_L40S, "g6e.xlarge", DAY, "abc1234")
    assert names == ("g6e.xlarge-learner.json", "g6e.xlarge-infer.json")
    assert "bench --instance g6e.xlarge" in script
    assert "--device cuda --batch 64 --batch 256 --batch 1024" in script
    assert '--actor-id "bench-$i" --policy purposeful --max-games "$per_proc"' in script
    assert "per_proc=$(( (512 + procs - 1) / procs ))" in script
    assert '--shards "$work/runs/exp1-bench/shards"' in script
    assert 'bench-infer --checkpoint "$checkpoint"' in script
    assert "bc --run-id exp1-bench" in script
    for name in names:
        assert f"--arg file {name}" in script
