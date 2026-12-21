"""The wait at the top of every benchmark script for the host to finish booting.

Run Command reaches a host as soon as SSM Agent registers, which can be before cloud-init has run
the user data that starts Docker and, on a GPU host, installs the NVIDIA container toolkit. A
`docker` call in that window fails with "Cannot connect to the Docker daemon". The script first
waits for `cloud-init status --wait` and then until `docker info` answers, both within one
deadline. When the deadline passes, the script exits 1 with a message that names the step.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Final


@dataclass(frozen=True)
class _HostReady:
    timeout_seconds: int = 600
    docker_poll_seconds: int = 5
    # `timeout` exits with this status when the command it runs is still going at the limit.
    timed_out_status: int = 124


HOST_READY: Final = _HostReady()


def wait_for_host_lines(
    timeout_seconds: int = HOST_READY.timeout_seconds,
    poll_seconds: int = HOST_READY.docker_poll_seconds,
) -> list[str]:
    """Bash lines that block until cloud-init is done and the Docker daemon answers, or exit 1
    after `timeout_seconds`. A cloud-init that finished with errors is logged, and the Docker
    check then decides."""
    return [
        f"ready_deadline=$(( SECONDS + {timeout_seconds} ))",
        "init_status=0",
        f"timeout {timeout_seconds} cloud-init status --wait > /dev/null || init_status=$?",
        f'if [ "$init_status" -eq {HOST_READY.timed_out_status} ]; then',
        f'  echo "cloud-init did not finish within {timeout_seconds} s" >&2',
        "  exit 1",
        "fi",
        'if [ "$init_status" -ne 0 ]; then',
        '  echo "cloud-init finished with status $init_status:" >&2',
        "  cloud-init status --long >&2 || true",
        "fi",
        "until docker info > /dev/null 2>&1; do",
        '  if [ "$SECONDS" -ge "$ready_deadline" ]; then',
        f'    echo "the Docker daemon did not answer within {timeout_seconds} s of the start" >&2',
        "    exit 1",
        "  fi",
        f"  sleep {poll_seconds}",
        "done",
        'echo "host ready after $SECONDS s"',
    ]
