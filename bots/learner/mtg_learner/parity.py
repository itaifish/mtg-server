"""Gates a checkpoint before `latest.json` names it: the exported graph must match PyTorch."""

from __future__ import annotations

import hashlib
import subprocess
from collections.abc import Sequence
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Protocol

import numpy as np
import onnxruntime as ort
import torch
from mtg_contract.columnar import Padded
from mtg_contract.parity import RowParity, Tolerance, compare_row
from numpy.typing import NDArray
from torch import nn

from mtg_learner.batch import PADDED_FIELDS, to_tensors
from mtg_learner.export import CPU, inference_copy

POLICY_FILE = "policy.onnx"
ORT_PROVIDERS = ("CPUExecutionProvider",)
PARITY_SUBCOMMAND = "parity"
CHECKPOINT_FLAG = "--checkpoint"
HASH_CHUNK = 1 << 20


@dataclass(frozen=True)
class ParityResult:
    tool: str
    passed: bool
    rows: int
    max_abs_diff: float
    max_kl: float
    detail: str

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


class ParityGate(Protocol):
    def check(self, checkpoint_dir: Path, model: nn.Module, sample: Padded) -> ParityResult: ...


def torch_outputs(model: nn.Module, padded: Padded) -> tuple[NDArray[np.float32], ...]:
    with torch.no_grad():
        logits, value = inference_copy(model)(*to_tensors(padded, CPU))
    return logits.numpy(), value.numpy()


def onnx_outputs(path: Path, padded: Padded) -> tuple[NDArray[np.float32], ...]:
    session = ort.InferenceSession(str(path), providers=list(ORT_PROVIDERS))
    feeds = {name: getattr(padded, name) for name in PADDED_FIELDS}
    logits, value = session.run(None, feeds)
    return np.asarray(logits, dtype=np.float32), np.asarray(value, dtype=np.float32)


def compare_outputs(
    expected: Sequence[NDArray[np.float32]],
    actual: Sequence[NDArray[np.float32]],
    cand_mask: NDArray[np.bool_],
    tolerance: Tolerance,
) -> list[RowParity]:
    """Compares each row's legal log-probabilities and value with `compare_row`."""
    expected_logits, expected_value = expected
    actual_logits, actual_value = actual
    rows = []
    for row in range(len(cand_mask)):
        legal = cand_mask[row]
        rows.append(
            compare_row(
                expected_logits[row][legal].tolist(),
                actual_logits[row][legal].tolist(),
                float(expected_value[row]),
                float(actual_value[row]),
                tolerance,
            )
        )
    return rows


def summarize(tool: str, rows: Sequence[RowParity], tolerance: Tolerance) -> ParityResult:
    failed = sum(not tolerance.passes(row) for row in rows)
    return ParityResult(
        tool=tool,
        passed=failed == 0 and bool(rows),
        rows=len(rows),
        max_abs_diff=max((row.max_abs_diff for row in rows), default=0.0),
        max_kl=max((row.kl for row in rows), default=0.0),
        detail=f"{failed} of {len(rows)} rows outside tolerance",
    )


@dataclass(frozen=True)
class OnnxRuntimeParity:
    """PyTorch float32 against onnxruntime on CPU, on rows from the training data."""

    tool: str = "onnxruntime-cpu"

    def check(self, checkpoint_dir: Path, model: nn.Module, sample: Padded) -> ParityResult:
        tolerance = Tolerance.from_spec()
        rows = compare_outputs(
            torch_outputs(model, sample),
            onnx_outputs(checkpoint_dir / POLICY_FILE, sample),
            sample.cand_mask,
            tolerance,
        )
        return summarize(self.tool, rows, tolerance)


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        while chunk := handle.read(HASH_CHUNK):
            digest.update(chunk)
    return digest.hexdigest()


@dataclass(frozen=True)
class CommandParity:
    """Runs `mtg-bot parity --checkpoint <dir>`, the Rust `ort` gate. Exit code 0 passes."""

    binary: Path

    def check(self, checkpoint_dir: Path, model: nn.Module, sample: Padded) -> ParityResult:
        del model, sample
        done = subprocess.run(
            [str(self.binary), PARITY_SUBCOMMAND, CHECKPOINT_FLAG, str(checkpoint_dir)],
            capture_output=True,
            text=True,
            check=False,
        )
        tool = f"{self.binary.name} sha256:{file_sha256(self.binary)}"
        detail = (done.stdout + done.stderr).strip()
        return ParityResult(tool, done.returncode == 0, 0, 0.0, 0.0, detail)


@dataclass(frozen=True)
class AllParity:
    gates: tuple[ParityGate, ...]

    def check_all(
        self, checkpoint_dir: Path, model: nn.Module, sample: Padded
    ) -> list[ParityResult]:
        return [gate.check(checkpoint_dir, model, sample) for gate in self.gates]
