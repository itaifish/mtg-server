"""Experiment 1 run control. From `bots/ops`: `uv run run.py --help`."""

import sys

from mtg_ops.run_cli import entrypoint

if __name__ == "__main__":
    sys.exit(entrypoint())
