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
        {"rows": [{"decisions_per_second": 6000.0}, {"decisions_per_second": 7500.0}]},
    )
    infer = write_json(
        tmp_path / "infer.json",
        {"rows": [{"batch": 64, "decisions_per_second": 30000.0, "p50_ms": 1, "p99_ms": 3}]},
    )
    env = write_json(
        tmp_path / "env.json",
        {
            "processes": 16,
            "seconds": 1800.0,
            "cells": [
                {
                    "first": "ruby-storm",
                    "second": "esper-goryos",
                    "games": 20000,
                    "policy_decisions": [2_000_000, 1_860_000],
                },
                {
                    "first": "esper-goryos",
                    "second": "ruby-storm",
                    "games": 14560,
                    "policy_decisions": [1_400_000, 1_410_080],
                },
            ],
        },
    )
    return learner, infer, env
