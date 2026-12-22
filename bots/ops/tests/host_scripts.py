"""Runs the GPU and actor host scripts from `infra/lib/bots/host` with fake `aws`, `curl`, `docker`
and `install` commands, and returns the container command lines they start."""

from __future__ import annotations

import json
import os
import re
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Final

from mtg_ops.run_config import RunConfig
from mtg_ops.stack import STACK, Repository

HOST_DIR: Final = Path(__file__).resolve().parents[3] / "infra" / "lib" / "bots" / "host"
CONTAINER_SCRIPT: Final = "mtg-bots-container.sh"
PUBLISH_SCRIPT: Final = "mtg-bots-publish-endpoint.sh"
SYNC_SCRIPT: Final = "mtg-bots-checkpoint-sync.sh"
PLACEHOLDER: Final = re.compile(r"@@([A-Z_]+)@@")


@dataclass(frozen=True)
class FakeHost:
    instance_id: str = "i-0123456789abcdef0"
    private_ip: str = "10.42.1.38"
    log_group_prefix: str = "/mtg-bots/exp1"


HOST: Final = FakeHost()

# Values for the `@@NAME@@` placeholders, as `host-user-data.ts` fills them.
TEMPLATE_VALUES: Final = {
    "REGION": STACK.region,
    "BUCKET": STACK.bucket,
    "REGISTRY": STACK.registry,
    "RUN_PARAMETER": STACK.run_parameter,
    "INFER_PARAMETER": STACK.infer_parameter,
    "LOG_GROUP_PREFIX": HOST.log_group_prefix,
    "INFER_PORT": str(STACK.infer_port),
    "REPO_CPU": Repository.CPU.value,
    "REPO_GPU": Repository.GPU.value,
    "REPO_LEARNER": Repository.LEARNER.value,
    "DATA_DIR": STACK.data_dir,
    "CHECKPOINT_SYNC_SECONDS": "15",
}

# Each fake keeps its state in files under $FAKE_STATE: SSM parameters by name, and the argv of
# `docker run` separated by NUL bytes.
_FAKE_AWS: Final = r"""#!/bin/bash
if [[ "$1" == s3 ]]; then
	printf '%s\n' "$*" >>"$FAKE_STATE/s3.log"
	# No S3 object exists, so `aws s3 ls` of a key finds nothing.
	[[ "$2" != ls ]]
	exit
fi
service="$1 $2"
shift 2
name="" value=""
while (( $# )); do
	case "$1" in
	--name) name="$2"; shift ;;
	--value) value="$2"; shift ;;
	esac
	shift
done
file="$FAKE_STATE/ssm/${name//\//_}"
case "$service" in
"ssm get-parameter") cat "$file" ;;
"ssm put-parameter") mkdir -p "$FAKE_STATE/ssm"; printf '%s' "$value" >"$file" ;;
"ecr get-login-password") echo password ;;
*) echo "fake aws: unexpected $service" >&2; exit 2 ;;
esac
"""

_FAKE_CURL: Final = f"""#!/bin/bash
url="${{!#}}"
case "$url" in
*/api/token) echo token ;;
*/meta-data/instance-id) echo {HOST.instance_id} ;;
*/meta-data/local-ipv4) echo {HOST.private_ip} ;;
*) echo "fake curl: unexpected $url" >&2; exit 2 ;;
esac
"""

_FAKE_DOCKER: Final = r"""#!/bin/bash
case "$1" in
login) cat >/dev/null ;;
run) shift; printf '%s\0' "$@" >"$FAKE_STATE/docker-run" ;;
*) echo "fake docker: unexpected $1" >&2; exit 2 ;;
esac
"""

# The scripts create and chown directories under the data directory, which needs root.
_NO_OP: Final = "#!/bin/bash\nexit 0\n"

_FAKES: Final = {
    "aws": _FAKE_AWS,
    "curl": _FAKE_CURL,
    "docker": _FAKE_DOCKER,
    "install": _NO_OP,
    "mkdir": _NO_OP,
    "chown": _NO_OP,
}


@dataclass(frozen=True)
class Container:
    """What one `docker run` starts: its environment and the image's command line."""

    env: dict[str, str]
    argv: list[str]

    def to_dict(self) -> dict[str, object]:
        return {"env": self.env, "argv": self.argv}


def render(name: str) -> str:
    text = (HOST_DIR / name).read_text()
    rendered = PLACEHOLDER.sub(lambda match: TEMPLATE_VALUES[match.group(1)], text)
    if PLACEHOLDER.search(rendered):
        raise AssertionError(f"{name} has a placeholder the test does not fill")
    return rendered


class Host:
    """A fake host under `root`. The scripts it runs see `run` in the run parameter."""

    def __init__(self, root: Path, run: RunConfig) -> None:
        self.root = root
        self.state = root / "state"
        self.bin = root / "bin"
        self.bin.mkdir(parents=True)
        (self.state / "ssm").mkdir(parents=True)
        for command, body in _FAKES.items():
            path = self.bin / command
            path.write_text(body)
            path.chmod(0o755)
        self._set_parameter(STACK.run_parameter, run.to_json())

    def _set_parameter(self, name: str, value: str) -> None:
        (self.state / "ssm" / name.replace("/", "_")).write_text(value)

    def _run(self, name: str, *args: str) -> None:
        script = self.root / name
        script.write_text(render(name))
        env = {
            **os.environ,
            "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
            "FAKE_STATE": str(self.state),
        }
        subprocess.run(["bash", str(script), *args], env=env, check=True, capture_output=True)

    def publish_endpoint(self) -> None:
        self._run(PUBLISH_SCRIPT)

    def restore(self) -> list[list[str]]:
        """The `aws s3` commands that `mtg-bots-checkpoint-sync restore` runs."""
        self._run(SYNC_SCRIPT, "restore")
        log = (self.state / "s3.log").read_text().splitlines()
        return [line.split(" ") for line in log]

    def start(self, workload: str, index: str = "0") -> Container:
        self._run(CONTAINER_SCRIPT, workload, index)
        raw = (self.state / "docker-run").read_bytes().decode().split("\0")[:-1]
        image = next(i for i, arg in enumerate(raw) if arg.startswith(f"{STACK.registry}/"))
        options = raw[:image]
        env = dict(options[i + 1].split("=", 1) for i, arg in enumerate(options) if arg == "-e")
        return Container(env, raw[image + 1 :])


def dump(fixture: dict[str, object]) -> str:
    return json.dumps(fixture, indent=2, sort_keys=True) + "\n"
