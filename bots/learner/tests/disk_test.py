import io
import json
import logging
from pathlib import Path

import pytest

from mtg_learner.disk import BYTES_PER_GIB, FREE_METRIC, DiskSettings, DiskWatch, Usage
from mtg_learner.metrics import EmfSink

RUN = "run"
SETTINGS = DiskSettings(interval_seconds=0.01, warn_free_gib=20.0)
TOTAL_GIB = 200
REPORTS = 2


def _watch(free_gib: float, out: io.StringIO) -> DiskWatch:
    free = int(free_gib * BYTES_PER_GIB)
    total = TOTAL_GIB * BYTES_PER_GIB
    return DiskWatch(
        Path("/data"), EmfSink(RUN, out), SETTINGS, lambda path: Usage(total, total - free, free)
    )


def _metrics(out: io.StringIO) -> list[float]:
    return [json.loads(line)[FREE_METRIC] for line in out.getvalue().splitlines()]


def test_the_free_space_is_emitted_as_a_metric(caplog: pytest.LogCaptureFixture) -> None:
    out = io.StringIO()
    assert _watch(150, out).report() == pytest.approx(150)
    assert _metrics(out) == [pytest.approx(150)]
    assert not caplog.records


def test_a_nearly_full_disk_logs_a_warning(caplog: pytest.LogCaptureFixture) -> None:
    out = io.StringIO()
    with caplog.at_level(logging.WARNING):
        _watch(5, out).report()
    assert "5.0 GiB free" in caplog.text


def test_the_watch_reports_until_stopped() -> None:
    out = io.StringIO()
    watch = _watch(100, out)
    thread = watch.start()
    while len(_metrics(out)) < REPORTS:
        thread.join(SETTINGS.interval_seconds)
    watch.stop()
    thread.join()
    assert not thread.is_alive()


def test_a_failed_read_is_logged_and_the_watch_keeps_going(
    caplog: pytest.LogCaptureFixture,
) -> None:
    def failing(path: Path) -> Usage:
        raise FileNotFoundError(path)

    watch = DiskWatch(Path("/missing"), EmfSink(RUN, io.StringIO()), SETTINGS, failing)
    with caplog.at_level(logging.WARNING):
        thread = watch.start()
        while "cannot read" not in caplog.text:
            thread.join(SETTINGS.interval_seconds)
        watch.stop()
        thread.join()
