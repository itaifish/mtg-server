"""`mtg-learner`: behavior cloning, PPO, the Step 2 benchmark and the CPU smoke run."""

from __future__ import annotations

import argparse
import json
import os
import signal
import sys
from collections.abc import Sequence
from dataclasses import asdict
from pathlib import Path
from types import FrameType

import torch

from mtg_learner.archive import Archive, DiskOnly, S3Archive
from mtg_learner.batch import Episode
from mtg_learner.bench import DEFAULT_BATCHES, BenchOptions, run_bench
from mtg_learner.checkpoint import CHECKPOINTS, CheckpointStore, Stage
from mtg_learner.config import RunConfig, apply_overrides, load_or_create
from mtg_learner.data import Mode, decode_shard
from mtg_learner.disk import DiskWatch
from mtg_learner.gpu_memory import cap_gpu_memory
from mtg_learner.loop import Learner, LoopDeps, Setup, StopRules
from mtg_learner.metrics import EmfSink
from mtg_learner.parity import AllParity, CommandParity, OnnxRuntimeParity, ParityGate
from mtg_learner.s3_store import S3_SCHEME, Boto3Objects, S3Location, S3ShardStore
from mtg_learner.shards import LocalShardStore, ShardKey, ShardStore
from mtg_learner.smoke import SmokeOptions, run_smoke

DATA_DIR_VAR = "MTG_BOTS_DATA_DIR"
RUN_ID_VAR = "MTG_BOTS_RUN_ID"
BUCKET_VAR = "MTG_BOTS_BUCKET"
DEFAULT_DATA_DIR = "."
RUNS = "runs"
SHARDS = "shards"
CONFIG_FILE = "config.json"
CUDA = "cuda"
CPU = "cpu"


class StopFlag:
    """Set by SIGTERM or SIGINT. The loop then finishes the update and writes a full checkpoint."""

    def __init__(self) -> None:
        self.raised = False

    def __call__(self) -> bool:
        return self.raised

    def install(self) -> None:
        for number in (signal.SIGTERM, signal.SIGINT):
            signal.signal(number, self._handle)

    def _handle(self, number: int, frame: FrameType | None) -> None:
        del number, frame
        self.raised = True


def _device(name: str | None) -> torch.device:
    return torch.device(name or (CUDA if torch.cuda.is_available() else CPU))


def _shard_store(source: str | None, run_dir: Path, run_id: str) -> ShardStore:
    if source is None and os.environ.get(BUCKET_VAR):
        source = f"{S3_SCHEME}://{os.environ[BUCKET_VAR]}/{RUNS}/{run_id}/{SHARDS}/"
    if source is not None and source.startswith(f"{S3_SCHEME}://"):
        return S3ShardStore(S3Location.parse(source), Boto3Objects())
    return LocalShardStore(Path(source) if source else run_dir / SHARDS)


def _archive(run_id: str) -> Archive:
    """S3 is the record of a run with a bucket, where the host pushes its checkpoints."""
    bucket = os.environ.get(BUCKET_VAR)
    if not bucket:
        return DiskOnly()
    location = S3Location.parse(f"{S3_SCHEME}://{bucket}/{RUNS}/{run_id}/{CHECKPOINTS}/")
    return S3Archive(location, Boto3Objects())


def _gates(binary: str | None) -> AllParity:
    gates: list[ParityGate] = [OnnxRuntimeParity()]
    if binary:
        gates.append(CommandParity(Path(binary)))
    return AllParity(tuple(gates))


def _train(args: argparse.Namespace, stage: Stage) -> int:
    run_id: str = args.run_id
    data_dir = Path(args.data_dir)
    run_dir = data_dir / RUNS / run_id
    device = _device(args.device)
    if args.gpu_memory_mib is not None and device.type == CUDA:
        cap_gpu_memory(device, args.gpu_memory_mib)
    fresh = RunConfig(
        run_id=run_id,
        bf16=args.bf16 if args.bf16 is not None else device.type == CUDA,
        compile=args.compile,
    )
    config = load_or_create(run_dir / CONFIG_FILE, apply_overrides(fresh, args.set))
    stop = StopFlag()
    stop.install()
    sink = EmfSink(run_id)
    DiskWatch(data_dir, sink).start()
    deps = LoopDeps(
        store=_shard_store(args.shards, run_dir, run_id),
        checkpoints=CheckpointStore(run_dir, run_id, _archive(run_id)),
        gates=_gates(args.parity_binary),
        sink=sink,
        should_stop=stop,
    )
    rules = StopRules(
        idle_seconds=args.idle_seconds,
        target_games=args.target_games,
        max_updates=args.max_updates,
    )
    init_from = Path(args.init_from) if getattr(args, "init_from", None) else None
    summary = Learner(Setup(config, stage, device, rules, init_from), deps).run()
    final = summary.final
    print(
        json.dumps(
            {
                "final": None if final is None else final.to_dict(),
                "resumed_from": summary.resumed_from,
            }
        )
    )
    return 0


def _bench(args: argparse.Namespace) -> int:
    device = _device(args.device)
    episodes: list[Episode] = []
    if args.shards:
        store = LocalShardStore(Path(args.shards))
        for raw in store.list_keys(None):
            key = ShardKey.parse(raw)
            if key is not None:
                episodes.extend(decode_shard(key, store.read(raw), Mode.CLONING).episodes)
    options = BenchOptions(
        out_root=Path(args.out_dir),
        instance=args.instance,
        seconds=args.seconds,
        batches=tuple(args.batch),
        compile_settings=tuple(args.compile_settings),
        bf16=args.bf16 if args.bf16 is not None else device.type == CUDA,
    )
    report, path = run_bench(options, episodes, device)
    print(json.dumps({"path": str(path), **asdict(report)}, indent=2))
    return 0


def _smoke(args: argparse.Namespace) -> int:
    options = SmokeOptions(work_dir=Path(args.work_dir), tiny=args.tiny, rounds=args.rounds)
    report = run_smoke(options, torch.device(CPU))
    print(json.dumps(asdict(report), indent=2))
    return 0


def _training_arguments(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--run-id", default=os.environ.get(RUN_ID_VAR), required=RUN_ID_VAR not in os.environ
    )
    parser.add_argument(
        "--data-dir",
        default=os.environ.get(DATA_DIR_VAR, DEFAULT_DATA_DIR),
        help="holds runs/<run-id>/",
    )
    parser.add_argument(
        "--shards",
        help="a shard directory or s3://bucket/prefix/, by default the run's S3 prefix when "
        "MTG_BOTS_BUCKET is set and runs/<run-id>/shards/ otherwise",
    )
    parser.add_argument("--device", help="cuda or cpu; default cuda when available")
    parser.add_argument(
        "--bf16",
        action=argparse.BooleanOptionalAction,
        default=None,
        help="bf16 autocast; default on for cuda",
    )
    parser.add_argument("--compile", action="store_true", help="train through torch.compile")
    parser.add_argument(
        "--gpu-memory-mib",
        type=int,
        help="the most GPU memory the PyTorch allocator may hold, in MiB; ignored on the cpu",
    )
    parser.add_argument(
        "--parity-binary",
        help="mtg-bot, run as `mtg-bot parity --checkpoint <dir>` before publishing",
    )
    parser.add_argument(
        "--set",
        action="append",
        default=[],
        metavar="SECTION.KEY=JSON",
        help="config override for a new run",
    )
    parser.add_argument("--idle-seconds", type=float, help="stop after this long with no new shard")
    parser.add_argument(
        "--target-games", type=int, help="stop once the run has accepted this many games"
    )
    parser.add_argument(
        "--max-updates", type=int, help="stop after this many updates in this process"
    )


def parser() -> argparse.ArgumentParser:
    root = argparse.ArgumentParser(prog="mtg-learner")
    commands = root.add_subparsers(dest="command", required=True)
    bc = commands.add_parser("bc", help="behavior cloning; tags bc-final when it stops")
    _training_arguments(bc)
    bc.set_defaults(handler=lambda args: _train(args, Stage.CLONING))
    ppo = commands.add_parser("ppo", help="decoupled PPO with V-trace on self-play shards")
    _training_arguments(ppo)
    ppo.add_argument(
        "--init-from", help="checkpoint directory whose weights start a new run, such as bc-final"
    )
    ppo.set_defaults(handler=lambda args: _train(args, Stage.PPO))
    bench = commands.add_parser("bench", help="the Step 2 learner benchmark")
    bench.add_argument(
        "--out-dir", default=".", help="writes bench/<date>/<instance>.json under it"
    )
    bench.add_argument("--instance", required=True, help="instance type, such as g6.2xlarge")
    bench.add_argument(
        "--shards", help="a directory of cloning shards for real padding; synthetic rows without it"
    )
    bench.add_argument("--device")
    bench.add_argument("--seconds", type=float, default=60.0)
    bench.add_argument("--batch", type=int, action="append", default=None)
    bench.add_argument(
        "--compile-settings",
        type=lambda text: text == "on",
        nargs="+",
        default=[False, True],
        metavar="on|off",
    )
    bench.add_argument("--bf16", action=argparse.BooleanOptionalAction, default=None)
    bench.set_defaults(handler=_bench)
    smoke = commands.add_parser("smoke", help="the CPU smoke run on the toy task")
    smoke.add_argument("--work-dir", required=True)
    smoke.add_argument("--tiny", action="store_true", help="a small model instead of the full one")
    smoke.add_argument("--rounds", type=int, default=SmokeOptions.rounds)
    smoke.set_defaults(handler=_smoke)
    return root


def main(argv: Sequence[str] | None = None) -> int:
    args = parser().parse_args(argv)
    if getattr(args, "batch", ()) is None:
        args.batch = list(DEFAULT_BATCHES)
    code: int = args.handler(args)
    return code


if __name__ == "__main__":
    sys.exit(main())
