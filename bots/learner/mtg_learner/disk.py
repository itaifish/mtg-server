"""Free space on the data volume, reported once a minute.

The GPU host keeps checkpoints, the Docker images and the containers' files on one root volume.
A full volume can stop the learner and the inference service with no error from either in the
logs, so the learner reports the free space as the `DataDiskFreeGiB` metric each minute and logs
a warning while it is under `DISK.warn_free_gib`. The report runs on a separate thread, so it
keeps coming while the training loop waits on something else.
"""

from __future__ import annotations

import logging
import shutil
import threading
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Final, NamedTuple

from mtg_learner.metrics import EmfSink

LOG = logging.getLogger(__name__)
BYTES_PER_GIB: Final = 1 << 30
FREE_METRIC: Final = "DataDiskFreeGiB"


@dataclass(frozen=True)
class DiskSettings:
    interval_seconds: float = 60.0
    warn_free_gib: float = 20.0


DISK: Final = DiskSettings()


class Usage(NamedTuple):
    total: int
    used: int
    free: int


@dataclass
class DiskWatch:
    path: Path
    sink: EmfSink
    settings: DiskSettings = DISK
    usage: Callable[[Path], Usage] = lambda path: Usage(*shutil.disk_usage(path))
    stopped: threading.Event = field(default_factory=threading.Event)

    def report(self) -> float:
        """Emits the free space in GiB and returns it."""
        free = self.usage(self.path).free / BYTES_PER_GIB
        self.sink.emit({FREE_METRIC: free})
        if free < self.settings.warn_free_gib:
            LOG.warning(
                "%s has %.1f GiB free, under %.0f GiB; a full disk stops the learner",
                self.path,
                free,
                self.settings.warn_free_gib,
            )
        return free

    def start(self) -> threading.Thread:
        thread = threading.Thread(target=self._run, name="disk-watch", daemon=True)
        thread.start()
        return thread

    def stop(self) -> None:
        self.stopped.set()

    def _run(self) -> None:
        while not self.stopped.is_set():
            try:
                self.report()
            except OSError as error:
                LOG.warning("cannot read the free space of %s: %s", self.path, error)
            self.stopped.wait(self.settings.interval_seconds)
