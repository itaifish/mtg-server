"""`mtg-bots-checkpoint-sync` against a directory that stands for the bucket.

restore copies the working set the learner and the inference service need to start, not every
checkpoint in S3. push uploads the pointer files after the checkpoint directories they name.
"""

from __future__ import annotations

import json
from pathlib import Path
from typing import Final

from mtg_ops.run_config import RunConfig
from tests.host_scripts import Host

RUN: Final = "exp1-ppo"
RUN_CONFIG: Final = RunConfig(RUN, "0123456789ab")
CHECKPOINT_FILES: Final = ("policy.onnx", "parity.arrow", "cursor.json", "manifest.json")
STATE: Final = "state.pt"
UPDATES: Final = range(1, 7)
LATEST: Final = 6
RESUME: Final = 4
TAG: Final = "milestone-1M"


def _id(update: int) -> str:
    return f"{RUN}-u{update:08d}"


def _pointer(update: int) -> str:
    return json.dumps({"checkpoint_id": _id(update), "policy_version": update})


def _write_checkpoints(root: Path) -> None:
    for update in UPDATES:
        directory = root / _id(update)
        directory.mkdir(parents=True)
        for name in (*CHECKPOINT_FILES, STATE):
            (directory / name).write_text(name)
    (root / "latest.json").write_text(_pointer(LATEST))
    (root / "resume.json").write_text(_pointer(RESUME))
    (root / "past_pool.json").write_text(json.dumps({"checkpoints": [_id(2)]}))
    (root / "tags").mkdir()
    (root / "tags" / f"{TAG}.json").write_text(_pointer(2))


def _host(tmp_path: Path) -> tuple[Host, Path]:
    data = tmp_path / "data"
    return Host(tmp_path / "host", RUN_CONFIG, data), data / "runs" / RUN / "checkpoints"


def _files(root: Path) -> set[str]:
    return {path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()}


def test_restore_copies_the_pointers_and_the_resume_and_latest_checkpoints(
    tmp_path: Path,
) -> None:
    host, local = _host(tmp_path)
    _write_checkpoints(host.bucket / "runs" / RUN / "checkpoints")
    host.restore()
    checkpoint_files = {
        f"{_id(update)}/{name}"
        for update in (RESUME, LATEST)
        for name in (*CHECKPOINT_FILES, STATE)
    }
    pointers = {"latest.json", "resume.json", "past_pool.json", f"tags/{TAG}.json"}
    assert _files(local) == checkpoint_files | pointers


def test_restore_of_a_run_that_has_not_started_copies_nothing(tmp_path: Path) -> None:
    host, local = _host(tmp_path)
    host.restore()
    assert _files(local) == set()


def test_push_uploads_the_pointers_after_the_checkpoints(tmp_path: Path) -> None:
    host, local = _host(tmp_path)
    _write_checkpoints(local)
    (local / f".{_id(7)}.staging").mkdir()
    (local / f".{_id(7)}.staging" / STATE).write_text(STATE)
    (local / "past_pool.json.tmp").write_text("{}")
    commands = host.push()
    remote = host.bucket / "runs" / RUN / "checkpoints"
    assert _files(remote) == _files(local) - {f".{_id(7)}.staging/{STATE}", "past_pool.json.tmp"}
    verbs = [command[1] for command in commands]
    assert verbs[0] == "sync"
    uploaded = [command[2].rsplit("/", 1)[-1] for command in commands if command[1] == "cp"]
    assert uploaded == ["latest.json", "resume.json"]
    sync = commands[0]
    assert {"latest.json", "resume.json"} <= {
        sync[index + 1] for index, option in enumerate(sync) if option == "--exclude"
    }
