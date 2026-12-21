"""A compile failure is recorded with its traceback and the uncompiled cases still report."""

import json
from pathlib import Path

import pytest
import torch
from torch._inductor.exc import InductorError

from mtg_learner.bench import Batches, BenchCase, BenchOptions, BenchRow, run_bench, run_case
from mtg_learner.config import RunConfig

CPU = torch.device("cpu")
COMPILE_ERROR = "scheduler could not lower this node"


def _compile_fails(
    base: RunConfig, case: BenchCase, batches: Batches, device: torch.device, seconds: float
) -> BenchRow:
    if case.compile:
        raise InductorError(RuntimeError(COMPILE_ERROR), None)
    return run_case(base, case, batches, device, seconds)


def _everything_fails(
    base: RunConfig, case: BenchCase, batches: Batches, device: torch.device, seconds: float
) -> BenchRow:
    raise InductorError(RuntimeError(COMPILE_ERROR), None)


def _options(tmp_path: Path) -> BenchOptions:
    return BenchOptions(
        tmp_path, "test-host", 0.2, batches=(8,), compile_settings=(True, False), bf16=False
    )


def test_a_failed_compile_is_recorded_and_the_uncompiled_rows_are_kept(tmp_path: Path) -> None:
    report, path = run_bench(_options(tmp_path), [], CPU, _compile_fails)
    assert [row.compile for row in report.rows] == [False]
    assert len(report.failures) == 1 and report.failures[0].compile
    assert COMPILE_ERROR in report.failures[0].error
    assert "Traceback" in report.failures[0].error
    written = json.loads(path.read_text())
    assert COMPILE_ERROR in written["failures"][0]["error"]


def test_a_failure_with_compile_off_fails_the_benchmark(tmp_path: Path) -> None:
    with pytest.raises(InductorError):
        run_bench(_options(tmp_path), [], CPU, _everything_fails)
