from pathlib import Path

import pytest

from mtg_ops.units import trained_rate
from tests.bench_fixtures import bench_files, write_json


def test_the_trained_rate_takes_the_compiled_rows_that_training_runs_with(tmp_path: Path) -> None:
    learner, _, _ = bench_files(tmp_path)
    assert trained_rate(learner) == 9000.0


def test_the_trained_rate_can_take_the_rows_with_compile_off(tmp_path: Path) -> None:
    learner, _, _ = bench_files(tmp_path)
    assert trained_rate(learner, compiled=False) == 7500.0


def test_a_learner_file_with_only_compiled_rows_is_refused_for_compile_off(
    tmp_path: Path,
) -> None:
    learner = write_json(
        tmp_path / "learner.json", {"rows": [{"compile": True, "decisions_per_second": 1.0}]}
    )
    with pytest.raises(ValueError, match=r"no learner rows with torch\.compile off"):
        trained_rate(learner, compiled=False)


def test_a_learner_file_whose_compiled_rows_failed_is_refused(tmp_path: Path) -> None:
    learner = write_json(
        tmp_path / "learner.json", {"rows": [{"compile": False, "decisions_per_second": 1.0}]}
    )
    with pytest.raises(ValueError, match=r"no learner rows with torch\.compile on"):
        trained_rate(learner)
