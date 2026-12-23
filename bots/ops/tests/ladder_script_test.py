"""Runs the ladder's Run Command script with fake `aws`, `docker` and host commands."""

from __future__ import annotations

import os
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Final

import pytest

from mtg_ops.ladder import LADDER, LadderPlan, ladder_plan, ladder_script, play_seconds
from mtg_ops.stack import STACK

TARGET: Final = "exp1-ppo-u00000352"
EARLIER: Final = ["exp1-ppo-u00000318"]
FAILED_STATUS: Final = 3
SCRIPT_SECONDS: Final = 30

# `docker ps` prints the ids in $FAKE_RUNNING. `docker run` logs its argv and exits with the
# status in $FAKE_STATE/status-<container name>, or 0.
_FAKE_DOCKER: Final = r"""#!/bin/bash
case "$1" in
	info|login) exit 0 ;;
	ps) [[ -n "${FAKE_RUNNING:-}" ]] && echo "$FAKE_RUNNING"; exit 0 ;;
	rm) shift; printf '%s\n' "rm $*" >>"$FAKE_STATE/docker.log"; exit 0 ;;
	run)
		printf '%s\n' "$*" >>"$FAKE_STATE/docker.log"
		name=""
		while [[ $# -gt 0 ]]; do
			if [[ "$1" == --name ]]; then name="$2"; fi
			shift
		done
		status_file="$FAKE_STATE/status-$name"
		[[ -f "$status_file" ]] && exit "$(cat "$status_file")"
		exit 0 ;;
esac
exit 0
"""

_FAKE_AWS: Final = r"""#!/bin/bash
printf '%s\n' "$*" >>"$FAKE_STATE/aws.log"
[[ "$1 $2" == "ssm get-parameter" ]] && echo "10.0.0.5:50051"
exit 0
"""

_NO_OP: Final = "#!/bin/bash\nexit 0\n"
# `install -d -o <uid> -g <gid> <dir>` needs root, so the fake only makes the directory.
_FAKE_INSTALL: Final = '#!/bin/bash\nmkdir -p "${!#}"\n'


@dataclass(frozen=True)
class Ran:
    status: int
    stderr: str
    docker: list[str]
    aws: list[str]


def _bin(directory: Path) -> Path:
    bin_dir = directory / "bin"
    bin_dir.mkdir()
    for name, body in {
        "docker": _FAKE_DOCKER,
        "aws": _FAKE_AWS,
        "cloud-init": _NO_OP,
        "install": _FAKE_INSTALL,
        "chown": _NO_OP,
    }.items():
        path = bin_dir / name
        path.write_text(body)
        path.chmod(0o755)
    return bin_dir


def _run(tmp_path: Path, plan: LadderPlan, running: str = "") -> Ran:
    state = tmp_path / "state"
    state.mkdir(exist_ok=True)
    data = tmp_path / "data"
    script = ladder_script("exp1-ppo", plan, "abc").replace(STACK.data_dir, str(data))
    env = {
        **os.environ,
        "PATH": f"{_bin(tmp_path)}:{os.environ['PATH']}",
        "FAKE_STATE": str(state),
        "FAKE_RUNNING": running,
    }
    data.mkdir()
    done = subprocess.run(
        ["bash", "-c", script],
        env=env,
        capture_output=True,
        text=True,
        timeout=SCRIPT_SECONDS,
        check=False,
    )

    def lines(name: str) -> list[str]:
        path = state / name
        return path.read_text().splitlines() if path.exists() else []

    return Ran(done.returncode, done.stderr, lines("docker.log"), lines("aws.log"))


def _plan() -> LadderPlan:
    return ladder_plan(TARGET, EARLIER, 32)


def _starts(ran: Ran) -> list[str]:
    return [line for line in ran.docker if line.startswith("run ")]


def _uploads(ran: Ran) -> list[str]:
    return [line for line in ran.aws if line.startswith("s3api put-object")]


def test_a_ladder_does_not_start_while_an_earlier_one_runs(tmp_path: Path) -> None:
    ran = _run(tmp_path, _plan(), running="0123456789ab")
    assert ran.status == LADDER.busy_status
    assert LADDER.busy_message in ran.stderr
    assert ran.docker == []
    assert _uploads(ran) == []


def test_every_container_name_carries_the_eval_id(tmp_path: Path) -> None:
    plan = _plan()
    ran = _run(tmp_path, plan)
    assert ran.status == 0, ran.stderr
    names = plan.container_names()
    assert len(set(names)) == plan.processes
    for name, start in zip(names, _starts(ran), strict=True):
        assert f"--name {name} " in start
        assert plan.eval_id in name
    assert len(_uploads(ran)) == plan.processes


def test_a_failed_container_waits_for_the_others_and_removes_them_all(tmp_path: Path) -> None:
    plan = _plan()
    state = tmp_path / "state"
    state.mkdir()
    (state / f"status-{plan.container_names()[0]}").write_text(str(FAILED_STATUS))
    ran = _run(tmp_path, plan)
    assert ran.status == FAILED_STATUS
    assert len(_starts(ran)) == plan.processes
    assert ran.docker[-1] == f"rm -f {' '.join(plan.container_names())}"
    assert _uploads(ran) == []


def test_the_containers_stop_before_the_run_command_timeout(tmp_path: Path) -> None:
    ran = _run(tmp_path, _plan())
    assert ran.status == 0, ran.stderr
    assert play_seconds() < LADDER.timeout_seconds
    script = ladder_script("exp1-ppo", _plan(), "abc")
    assert f"play_seconds=$(( {play_seconds()} - SECONDS ))" in script
    assert script.count('timeout "$play_seconds" docker run') == 1


@pytest.mark.parametrize("earlier", [[], EARLIER])
def test_every_ladder_plays_its_games_before_the_containers_stop(earlier: list[str]) -> None:
    plan = ladder_plan(TARGET, earlier, 32)
    assert plan.games == 672
    assert plan.expected_seconds <= play_seconds()
