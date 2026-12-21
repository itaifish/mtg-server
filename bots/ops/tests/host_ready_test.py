"""The host wait run by bash against fake `cloud-init` and `docker` commands."""

import shutil
import subprocess
from pathlib import Path

import pytest

from mtg_ops.bench_scripts import bench_script
from mtg_ops.host_ready import wait_for_host_lines
from mtg_ops.stack import FLEETS, Fleet

DAY = "2026-12-21"
TIMEOUT_SECONDS = 3
POLL_SECONDS = 1
# The fake Docker daemon answers on this call to `docker info`.
DOCKER_READY_CALL = 3
DOCKER_DOWN = "echo 'Cannot connect to the Docker daemon' >&2; exit 1"
CLOUD_INIT_DONE = "exit 0"
CLOUD_INIT_DEGRADED = (
    'if [ "$1 $2" = "status --wait" ]; then exit 2; fi; echo "status: degraded done"'
)
CLOUD_INIT_HANGS = "sleep 30"


def _fake(directory: Path, name: str, body: str) -> None:
    path = directory / name
    path.write_text(f"#!/bin/bash\n{body}\n")
    path.chmod(0o755)


def _docker_ready_after(calls: Path) -> str:
    return (
        f'echo call >> "{calls}"; '
        f'[ "$(wc -l < "{calls}")" -ge {DOCKER_READY_CALL} ] || {{ {DOCKER_DOWN}; }}'
    )


def _run(tmp_path: Path, cloud_init: str, docker: str) -> subprocess.CompletedProcess[str]:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    _fake(bin_dir, "cloud-init", cloud_init)
    _fake(bin_dir, "docker", docker)
    bash = shutil.which("bash")
    assert bash is not None
    script = "\n".join(
        ["set -euo pipefail", *wait_for_host_lines(TIMEOUT_SECONDS, POLL_SECONDS), "echo started"]
    )
    environment = {"PATH": f"{bin_dir}:/usr/bin:/bin"}
    return subprocess.run(
        [bash, "-c", script], capture_output=True, text=True, env=environment, check=False
    )


def test_the_script_waits_for_the_docker_daemon_then_starts(tmp_path: Path) -> None:
    calls = tmp_path / "calls"
    result = _run(tmp_path, CLOUD_INIT_DONE, _docker_ready_after(calls))
    assert result.returncode == 0, result.stderr
    assert "started" in result.stdout
    assert len(calls.read_text().splitlines()) == DOCKER_READY_CALL


def test_a_docker_daemon_that_never_answers_fails_with_a_clear_error(tmp_path: Path) -> None:
    result = _run(tmp_path, CLOUD_INIT_DONE, DOCKER_DOWN)
    assert result.returncode == 1
    assert "started" not in result.stdout
    assert f"the Docker daemon did not answer within {TIMEOUT_SECONDS} s" in result.stderr


def test_a_cloud_init_that_never_finishes_fails_with_a_clear_error(tmp_path: Path) -> None:
    result = _run(tmp_path, CLOUD_INIT_HANGS, "exit 0")
    assert result.returncode == 1
    assert f"cloud-init did not finish within {TIMEOUT_SECONDS} s" in result.stderr


def test_a_degraded_cloud_init_is_logged_and_docker_decides(tmp_path: Path) -> None:
    result = _run(tmp_path, CLOUD_INIT_DEGRADED, "exit 0")
    assert result.returncode == 0, result.stderr
    assert "cloud-init finished with status 2" in result.stderr
    assert "degraded done" in result.stderr
    assert "started" in result.stdout


@pytest.mark.parametrize("fleet", list(Fleet))
def test_every_bench_script_waits_for_the_host_before_its_first_docker_call(fleet: Fleet) -> None:
    script, _ = bench_script(fleet, FLEETS[fleet].instance_types[0], DAY, "abc1234")
    wait = script.index("cloud-init status --wait")
    assert wait < script.index("until docker info") < script.index("docker login")
    assert wait < script.index("docker run")
