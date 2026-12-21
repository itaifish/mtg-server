"""Benchmark files and a usage record shared by the U tests."""

import json
from pathlib import Path

from mtg_ops.usage import Usage, UsageEntry


def sample_usage(gpu_hours: float = 1.0, actor_hours: float = 0.5) -> Usage:
    return Usage(
        "2026-12-19T12:00:00+00:00",
        "2026-12-19T13:00:00+00:00",
        (
            UsageEntry("i-g1", "g6.2xlarge", "us-east-2a", "spot", gpu_hours, 0.40),
            UsageEntry("i-a1", "c8g.4xlarge", "us-east-2a", "spot", actor_hours, 0.16),
        ),
    )


def write_json(path: Path, raw: object) -> Path:
    path.write_text(json.dumps(raw))
    return path


def bench_files(tmp_path: Path) -> tuple[Path, Path, Path]:
    learner = write_json(
        tmp_path / "learner.json",
        {
            "instance_type": "g6.2xlarge",
            "rows": [
                {"compile": False, "decisions_per_second": 6000.0},
                {"compile": False, "decisions_per_second": 7500.0},
                {"compile": True, "decisions_per_second": 9000.0},
            ],
        },
    )
    infer = write_json(
        tmp_path / "infer.json",
        {
            "instance_type": "g6.2xlarge",
            "rows": [{"batch": 64, "decisions_per_second": 30000.0, "p50_ms": 1, "p99_ms": 3}],
        },
    )
    env = write_json(
        tmp_path / "env.json",
        {
            "instance_type": "c8g.4xlarge",
            "bot": "purposeful",
            "g_core": 34560 / 28800.0,
            "d": 193.0,
            "cells": [
                {
                    "cell": "ruby-storm/esper-goryos",
                    "threads": 16,
                    "seconds": 900.0,
                    "games": 20000,
                    "decisions_per_seat": [100.0, 93.0],
                },
                {
                    "cell": "esper-goryos/ruby-storm",
                    "threads": 16,
                    "seconds": 900.0,
                    "games": 14560,
                    "decisions_per_seat": [96.15384615384616, 96.84615384615384],
                },
            ],
        },
    )
    return learner, infer, env
