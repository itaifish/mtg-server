"""The Step 2 learner benchmark: trained decisions per second on real token and candidate
padding, for each batch size and `torch.compile` setting. Writes `bench/<date>/<instance>.json`.

Training runs with `torch.compile` off by default, so the cases with it off come first and must
pass. A case with it on that fails to compile goes into the report's `failures` with the full
traceback, and the benchmark carries on.
"""

from __future__ import annotations

import json
import platform
import time
import traceback
from collections.abc import Callable, Sequence
from dataclasses import asdict, dataclass, replace
from datetime import UTC, datetime
from pathlib import Path

import numpy as np
import torch
from mtg_contract.columnar import Padded
from torch._dynamo.exc import TorchDynamoException

from mtg_learner.batch import Episode, FlatIndex, gather
from mtg_learner.config import PpoConfig, RunConfig
from mtg_learner.distributions import masked_log_softmax
from mtg_learner.ppo import StepTargets, ppo_loss
from mtg_learner.runtime import Runtime, build_runtime
from mtg_learner.synthetic import Shape, random_padded

BENCH_DIR = "bench"
DATE_FORMAT = "%Y-%m-%d"
DEFAULT_BATCHES = (256, 1024)
COMPILE_SETTINGS = (False, True)
WARMUP_STEPS = 3
# Synthetic rows when no shards are given: up to 128 tokens and 16 candidates.
SYNTHETIC_SHAPE = Shape(batch=1, max_tokens=128, max_cands=16)
BENCH_RUN = "bench"


@dataclass(frozen=True)
class BenchCase:
    batch: int
    compile: bool
    bf16: bool


@dataclass(frozen=True)
class BenchRow:
    batch: int
    compile: bool
    bf16: bool
    steps: int
    seconds: float
    decisions_per_second: float
    mean_tokens: float
    mean_cands: float
    padded_tokens: float
    padded_cands: float


@dataclass(frozen=True)
class BenchFailure:
    """A case with `torch.compile` on that did not compile, with the full traceback."""

    batch: int
    compile: bool
    bf16: bool
    error: str


@dataclass(frozen=True)
class BenchReport:
    instance: str
    device: str
    torch_version: str
    host: str
    parameters: int
    data: str
    rows: tuple[BenchRow, ...]
    failures: tuple[BenchFailure, ...]


class Batches:
    """Minibatches with real padding: random rows of the given episodes, padded to the
    minibatch maximum, or synthetic rows when there are no episodes."""

    def __init__(self, episodes: Sequence[Episode], seed: int) -> None:
        self.episodes = episodes
        self.index = FlatIndex.of(episodes) if episodes else None
        self.rng = np.random.default_rng(seed)

    def next(self, size: int) -> Padded:
        if self.index is None:
            return random_padded(self.rng, replace(SYNTHETIC_SHAPE, batch=size))
        rows = self.rng.choice(len(self.index), size=size, replace=len(self.index) < size)
        return gather(self.episodes, self.index.minibatch(rows.astype(np.int64)).selections)


def _step(runtime: Runtime, padded: Padded, config: PpoConfig, rng: np.random.Generator) -> None:
    out = runtime.forward(padded)
    log_probs = masked_log_softmax(out.logits, out.cand_mask)
    size = len(padded.cand_mask)
    counts = torch.from_numpy(padded.cand_mask.sum(axis=1)).to(runtime.device)
    action = (torch.rand(size, device=runtime.device) * counts).long()
    targets = StepTargets(
        action=action,
        prox_logp=log_probs.detach().gather(1, action[:, None]).squeeze(1),
        advantage=torch.from_numpy(rng.normal(size=size).astype(np.float32)).to(runtime.device),
        rho=torch.ones(size, device=runtime.device),
        value_target=torch.zeros(size, device=runtime.device),
    )
    runtime.step(ppo_loss(log_probs, out.cand_mask, out.value, targets, config).total)


def run_case(
    base: RunConfig, case: BenchCase, batches: Batches, device: torch.device, seconds: float
) -> BenchRow:
    config = replace(base, compile=case.compile, bf16=case.bf16)
    ppo = base.ppo
    runtime = build_runtime(config, device, ppo)
    rng = np.random.default_rng(base.seed)
    for _ in range(WARMUP_STEPS):
        _step(runtime, batches.next(case.batch), ppo, rng)
    _sync(device)
    shapes: list[tuple[float, float, int, int]] = []
    steps = 0
    started = time.perf_counter()
    while time.perf_counter() - started < seconds:
        padded = batches.next(case.batch)
        shapes.append(
            (
                float(padded.token_mask.sum(axis=1).mean()),
                float(padded.cand_mask.sum(axis=1).mean()),
                padded.token_mask.shape[1],
                padded.cand_mask.shape[1],
            )
        )
        _step(runtime, padded, ppo, rng)
        steps += 1
    _sync(device)
    elapsed = time.perf_counter() - started
    means = np.array(shapes).mean(axis=0)
    return BenchRow(
        batch=case.batch,
        compile=case.compile,
        bf16=case.bf16,
        steps=steps,
        seconds=elapsed,
        decisions_per_second=steps * case.batch / elapsed,
        mean_tokens=float(means[0]),
        mean_cands=float(means[1]),
        padded_tokens=float(means[2]),
        padded_cands=float(means[3]),
    )


CaseRunner = Callable[[RunConfig, BenchCase, Batches, torch.device, float], BenchRow]


def _run_cases(
    cases: Sequence[BenchCase], measure: Callable[[BenchCase], BenchRow]
) -> tuple[tuple[BenchRow, ...], tuple[BenchFailure, ...]]:
    rows: list[BenchRow] = []
    failures: list[BenchFailure] = []
    for case in cases:
        try:
            rows.append(measure(case))
        except TorchDynamoException:
            if not case.compile:
                raise
            failures.append(
                BenchFailure(case.batch, case.compile, case.bf16, traceback.format_exc())
            )
    return tuple(rows), tuple(failures)


def _sync(device: torch.device) -> None:
    if device.type == "cuda":
        torch.cuda.synchronize(device)


def _device_name(device: torch.device) -> str:
    if device.type == "cuda":
        return torch.cuda.get_device_name(device)
    return f"cpu x{torch.get_num_threads()} threads"


@dataclass(frozen=True)
class BenchOptions:
    out_root: Path
    instance: str
    seconds: float
    batches: tuple[int, ...] = DEFAULT_BATCHES
    compile_settings: tuple[bool, ...] = COMPILE_SETTINGS
    bf16: bool = True


def run_bench(
    options: BenchOptions,
    episodes: Sequence[Episode],
    device: torch.device,
    run: CaseRunner = run_case,
) -> tuple[BenchReport, Path]:
    base = RunConfig(run_id=BENCH_RUN)
    batches = Batches(episodes, base.seed)
    cases = [
        BenchCase(batch, compiled, options.bf16)
        for compiled in sorted(options.compile_settings)
        for batch in options.batches
    ]
    rows, failures = _run_cases(
        cases, lambda case: run(base, case, batches, device, options.seconds)
    )
    probe = build_runtime(base, torch.device("cpu"), base.ppo)
    report = BenchReport(
        instance=options.instance,
        device=_device_name(device),
        torch_version=torch.__version__,
        host=platform.node(),
        parameters=sum(parameter.numel() for parameter in probe.raw.parameters()),
        data=f"{len(episodes)} episodes from shards" if episodes else "synthetic",
        rows=rows,
        failures=failures,
    )
    day = datetime.now(UTC).strftime(DATE_FORMAT)
    path = options.out_root / BENCH_DIR / day / f"{options.instance}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(asdict(report), indent=2))
    return report, path
