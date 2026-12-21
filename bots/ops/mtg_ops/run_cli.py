"""`run.py`: start, watch, advance and stop the Experiment 1 steps from the operator's machine."""

from __future__ import annotations

import argparse
import signal
import sys
from collections.abc import Callable, Sequence
from pathlib import Path
from types import FrameType, MappingProxyType
from typing import Final

from mtg_ops.boto_cloud import BotoCloud
from mtg_ops.clock import Clock, SystemClock
from mtg_ops.cloud import Cloud
from mtg_ops.control import Controller, Exit, StartRequest
from mtg_ops.dry_run import DryRunCloud
from mtg_ops.ledger import DryRunLedger, Ledger
from mtg_ops.nat import NatGatewayFailedError
from mtg_ops.offline_cloud import OfflineCloud
from mtg_ops.stack import STACK
from mtg_ops.steps import StepId
from mtg_ops.waits import WaitTimeoutError

DEFAULT_STATE_DIR: Final = Path.home() / ".mtg-bots" / "exp1"

# Commands that change the fleet. Ctrl-C, SIGTERM or a timed-out wait during one of them stops
# everything, so no host keeps running after run.py exits.
INTERRUPT_STOPS: Final = frozenset({"start", "watch", "finish", "advance"})
# Commands that print the step table only, so they need no AWS profile.
LOCAL_COMMANDS: Final = frozenset({"plan"})
PROGRESS_COUNT: Final = 8


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="run.py", description=__doc__)
    root.add_argument("--profile", default=STACK.profile)
    root.add_argument("--state-dir", type=Path, default=DEFAULT_STATE_DIR)
    root.add_argument(
        "--dry-run",
        action="store_true",
        help="print every AWS call; run the reads and skip the writes",
    )
    root.add_argument(
        "--offline",
        action="store_true",
        help="with --dry-run, serve the reads from a stack at rest instead of AWS",
    )
    root.add_argument(
        "--assume-spend",
        type=float,
        default=0.0,
        help="the spend meter value --offline reports",
    )
    commands = root.add_subparsers(dest="command", required=True)
    commands.add_parser("plan", help="print every step with its expected cost and cap")
    commands.add_parser("status", help="print the run parameter, groups, spend and active step")
    start = commands.add_parser("start", help="start one step")
    start.add_argument("step", choices=[step.value for step in StepId])
    start.add_argument("--image-tag", required=True, help="the git commit the images carry")
    start.add_argument("--probe", help="the probe to run in step 6a")
    start.add_argument("--yes", action="store_true", help="confirm a step that spends money")
    start.add_argument(
        "--expected-cost",
        type=float,
        help="replace the spec's expected cost, after recomputing it from the measured units",
    )
    commands.add_parser("watch", help="poll the active step; finish it at its target")
    commands.add_parser("finish", help="record the active step's usage and scale it to zero")
    advance = commands.add_parser("advance", help="finish the active step and start the next")
    advance.add_argument("--image-tag", required=True)
    advance.add_argument("--yes", action="store_true")
    commands.add_parser("stop", help="scale every group to zero and idle the run")
    progress = commands.add_parser("progress", help="print a run's newest progress records")
    progress.add_argument("--run", help="the run id, by default the run in the run parameter")
    progress.add_argument("--count", type=int, default=PROGRESS_COUNT, help="records to print")
    return root


def _cloud(args: argparse.Namespace, printer: Callable[[str], None]) -> Cloud:
    if args.offline and not args.dry_run:
        raise SystemExit("--offline needs --dry-run")
    if args.command in LOCAL_COMMANDS:
        return OfflineCloud(args.assume_spend)
    reads: Cloud = (
        OfflineCloud(args.assume_spend) if args.offline else BotoCloud(args.profile, STACK.region)
    )
    return DryRunCloud(reads, printer) if args.dry_run else reads


def _ledger(args: argparse.Namespace, printer: Callable[[str], None]) -> Ledger:
    root: Path = args.state_dir
    return DryRunLedger(root, printer) if args.dry_run else Ledger(root)


def _dispatch(controller: Controller, args: argparse.Namespace) -> Exit:
    handlers: MappingProxyType[str, Callable[[], Exit]] = MappingProxyType(
        {
            "plan": controller.plan,
            "status": controller.status,
            "start": lambda: controller.start(
                StartRequest(
                    StepId(args.step), args.image_tag, args.yes, args.probe, args.expected_cost
                )
            ),
            "watch": controller.watch,
            "finish": controller.finish,
            "advance": lambda: controller.advance(args.image_tag, args.yes),
            "stop": controller.stop,
            "progress": lambda: controller.progress(args.run, args.count),
        }
    )
    return handlers[args.command]()


def main(
    argv: Sequence[str] | None = None,
    cloud: Cloud | None = None,
    clock: Clock | None = None,
    printer: Callable[[str], None] = print,
) -> int:
    args = parser().parse_args(argv)
    controller = Controller(
        cloud if cloud is not None else _cloud(args, printer),
        _ledger(args, printer),
        clock if clock is not None else SystemClock(),
        printer,
    )
    try:
        return int(_dispatch(controller, args))
    except (KeyboardInterrupt, WaitTimeoutError, NatGatewayFailedError) as error:
        if args.command not in INTERRUPT_STOPS:
            return int(Exit.FAILED)
        reason = "Interrupted." if isinstance(error, KeyboardInterrupt) else str(error)
        printer(f"{reason} Stopping everything.")
        controller.stop()
        return int(Exit.FAILED)
    except Exception as error:
        # Any other error would leave the fleet and the NAT gateway running, so stop first and
        # then raise it with its traceback.
        if args.command in INTERRUPT_STOPS:
            printer(f"{type(error).__name__}: {error}. Stopping everything.")
            controller.stop()
        raise


def interrupt_on_sigterm(signum: int, frame: FrameType | None) -> None:
    """Turns SIGTERM into Ctrl-C, so `kill <pid>` stops the fleet the same way Ctrl-C does.

    A shell starts a background job with SIGINT ignored, so `kill -INT` does not reach a
    backgrounded run.py.
    """
    raise KeyboardInterrupt


def entrypoint() -> int:
    signal.signal(signal.SIGTERM, interrupt_on_sigterm)
    return main()


if __name__ == "__main__":
    sys.exit(entrypoint())
