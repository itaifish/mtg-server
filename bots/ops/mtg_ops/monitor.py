"""What `run.py watch` does on each poll of a training step besides the target and cap checks:
the GPU capacity fallback, the ladder, and a progress record every 15 minutes."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from typing import Final

from mtg_ops.capacity import GpuCapacity
from mtg_ops.clock import Clock
from mtg_ops.cloud import Cloud
from mtg_ops.ladder import LadderSchedule
from mtg_ops.ladder_runner import LadderRun, LadderRunner
from mtg_ops.progress import latest_summary
from mtg_ops.progress_log import ProgressLog
from mtg_ops.progress_metrics import fleet_metrics
from mtg_ops.progress_record import ProgressRecord


@dataclass(frozen=True)
class _MonitorTiming:
    progress_interval: timedelta = timedelta(minutes=15)


MONITOR_TIMING: Final = _MonitorTiming()


@dataclass(frozen=True)
class MonitoredStep:
    step: str
    run: LadderRun
    schedule: LadderSchedule = field(default_factory=LadderSchedule)


class TrainingMonitor:
    def __init__(
        self,
        cloud: Cloud,
        clock: Clock,
        printer: Callable[[str], None],
        monitored: MonitoredStep,
        spend: Callable[[], float | None],
    ) -> None:
        self.cloud = cloud
        self.clock = clock
        self.monitored = monitored
        self.spend = spend
        self.capacity = GpuCapacity(cloud, clock, printer)
        self.ladder = LadderRunner(cloud, clock, printer, monitored.run, monitored.schedule)
        self.log = ProgressLog(cloud, printer)
        self._last_record: datetime | None = None

    def tick(self) -> None:
        self.capacity.check()
        self.ladder.tick()
        now = self.clock.now()
        if self._last_record is None or now - self._last_record >= MONITOR_TIMING.progress_interval:
            self.log.append(self.record(now))
            self._last_record = now

    def record(self, now: datetime) -> ProgressRecord:
        run = self.monitored.run
        summary = latest_summary(self.cloud, run.run_id)
        since = now - MONITOR_TIMING.progress_interval
        return ProgressRecord.build(
            (now, self.monitored.step, run.run_id),
            None if summary is None else (summary.update, summary.games, summary.decisions),
            fleet_metrics(self.cloud, run.run_id, run.actor_processes, since, now),
            self.spend(),
            self.ladder.latest_rating(),
        )
