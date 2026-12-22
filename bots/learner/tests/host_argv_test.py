"""Parses every `mtg-learner` command line that the GPU host starts, as
`bots/ops/tests/host_argv_test.py` records them."""

from __future__ import annotations

import json
from pathlib import Path
from typing import Any, Final

import pytest

from mtg_learner.cli import parser
from mtg_learner.config import RunConfig, apply_overrides

FIXTURE: Final = (
    Path(__file__).resolve().parents[2] / "ops" / "tests" / "fixtures" / "host_argv.json"
)


def _learners() -> dict[str, dict[str, Any]]:
    runs: dict[str, dict[str, Any]] = json.loads(FIXTURE.read_text())["runs"]
    return {name: workloads["learner"] for name, workloads in runs.items()}


@pytest.mark.parametrize("name", sorted(_learners()))
def test_every_learner_command_line_parses_with_valid_overrides(
    name: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    container = _learners()[name]
    for variable, value in container["env"].items():
        monkeypatch.setenv(variable, value)
    args = parser().parse_args(container["argv"])
    assert args.run_id == container["env"]["MTG_BOTS_RUN_ID"]
    apply_overrides(RunConfig(run_id=args.run_id), args.set)
    init_from = getattr(args, "init_from", None)
    if init_from is not None:
        assert Path(init_from).is_relative_to(Path(args.data_dir) / "runs" / args.run_id)
