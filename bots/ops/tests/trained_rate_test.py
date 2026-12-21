from pathlib import Path

import pytest

from mtg_ops.units import trained_rate
from tests.bench_fixtures import bench_files, write_json


def test_the_trained_rate_ignores_rows_with_compile_on(tmp_path: Path) -> None:
    learner, _, _ = bench_files(tmp_path)
    assert trained_rate(learner) == 7500.0


def test_a_learner_file_with_only_compiled_rows_is_refused(tmp_path: Path) -> None:
    learner = write_json(
        tmp_path / "learner.json", {"rows": [{"compile": True, "decisions_per_second": 1.0}]}
    )
    with pytest.raises(ValueError, match=r"no learner rows with torch\.compile off"):
        trained_rate(learner)
