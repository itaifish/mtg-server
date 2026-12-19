"""The operator's local record of the run: the active step, `spend.json` and each step's files.

Layout under the state directory:

    active.json                the running step, or absent between steps
    spend.json                 FORMATS.md `spend.json`, one entry per finished step
    steps/<step>/usage.json    instance-hours and prices when the step finished
    bench/<yyyy-MM-dd>/*.json  Step 2 benchmark output
"""

from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any, Final

from mtg_ops.steps import StepId
from mtg_ops.usage import Usage


@dataclass(frozen=True)
class _Files:
    active: str = "active.json"
    spend: str = "spend.json"
    steps: str = "steps"
    usage: str = "usage.json"
    bench: str = "bench"
    date_format: str = "%Y-%m-%d"


FILES: Final = _Files()


@dataclass(frozen=True)
class Active:
    step: StepId
    started: datetime
    probe: str | None = None

    def to_json(self) -> str:
        raw = {"step": self.step.value, "started": self.started.isoformat(), "probe": self.probe}
        return json.dumps(raw)

    @classmethod
    def from_json(cls, text: str) -> Active:
        raw = json.loads(text)
        probe = raw.get("probe")
        return cls(StepId(raw["step"]), datetime.fromisoformat(raw["started"]), probe)


class Ledger:
    def __init__(self, root: Path) -> None:
        self.root = root

    def active(self) -> Active | None:
        path = self.root / FILES.active
        return Active.from_json(path.read_text()) if path.exists() else None

    def set_active(self, active: Active) -> None:
        self._write(self.root / FILES.active, active.to_json())

    def clear_active(self) -> None:
        self._remove(self.root / FILES.active)

    def _remove(self, path: Path) -> None:
        path.unlink(missing_ok=True)

    def spend(self) -> list[dict[str, Any]]:
        path = self.root / FILES.spend
        entries: list[dict[str, Any]] = json.loads(path.read_text()) if path.exists() else []
        return entries

    def record_spend(self, step: StepId, cumulative: float) -> None:
        """Keeps one entry per step. A repeated step, such as each 6a probe, keeps the highest."""
        entries = {str(entry["step"]): float(entry["cumulative"]) for entry in self.spend()}
        entries[step.value] = max(cumulative, entries.get(step.value, cumulative))
        raw = [{"step": key, "cumulative": round(value, 2)} for key, value in entries.items()]
        self._write(self.root / FILES.spend, json.dumps(raw, indent=2))

    def usage_path(self, step: StepId, probe: str | None) -> Path:
        name = step.value if probe is None else f"{step.value}-{probe}"
        return self.root / FILES.steps / name / FILES.usage

    def write_usage(self, step: StepId, probe: str | None, usage: Usage) -> Path:
        path = self.usage_path(step, probe)
        self._write(path, usage.to_json())
        return path

    def bench_path(self, day: datetime, name: str) -> Path:
        return self.root / FILES.bench / day.strftime(FILES.date_format) / name

    def write_bench(self, day: datetime, name: str, text: str) -> Path:
        path = self.bench_path(day, name)
        self._write(path, text)
        return path

    def _write(self, path: Path, text: str) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        staging = path.with_name(f".{path.name}.staging")
        staging.write_text(text)
        staging.replace(path)


class DryRunLedger(Ledger):
    """Reads the real state directory and prints each write instead of making it."""

    def __init__(self, root: Path, printer: Callable[[str], None]) -> None:
        super().__init__(root)
        self._print = printer

    def _write(self, path: Path, text: str) -> None:
        self._print(f"local write (skipped): {path}\n{text}")

    def _remove(self, path: Path) -> None:
        self._print(f"local remove (skipped): {path}")
