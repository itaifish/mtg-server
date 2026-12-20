"""Writes the parity test fixture: a tiny random-weight PolicyNet checkpoint with its PyTorch outputs.

The fixture checkpoint holds:

    policy.onnx            the network, exported by the learner with this contract's stamp
    parity.arrow           the first SAMPLE_ROWS golden rows with the PyTorch fp32 outputs
    golden.arrow           every golden row with the PyTorch fp32 outputs
    policy_perturbed.onnx  the same network with one value-head bias raised by PERTURBATION

`mtg-bot parity` must pass `policy.onnx` and fail `policy_perturbed.onnx` against the same
outputs. The golden rows come from `mtg-bot golden`. Run from the repository root with:

    target/release/mtg-bot golden --rows 128 --out bots/bot/fixtures/parity/v3/golden.arrow
    uv run --project bots/learner --extra cpu python bots/bot/scripts/make_parity_fixture.py
"""

from pathlib import Path

import pyarrow as pa
import torch
from mtg_contract.columnar import collate_batch
from pyarrow import ipc

from mtg_learner.config import ModelConfig
from mtg_learner.export import export_onnx
from mtg_learner.model import PolicyNet
from mtg_learner.parity_file import parity_batch

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures" / "parity"
GOLDEN = FIXTURES / "v3" / "golden.arrow"
CHECKPOINT = FIXTURES / "fixture-u00000001"
SEED = 20261219
SAMPLE_ROWS = 32
PERTURBATION = 1e-2
TINY = ModelConfig(d_model=16, layers=1, heads=2, feed_forward=32, head_hidden=16)


def read_golden() -> pa.RecordBatch:
    with ipc.open_stream(pa.memory_map(str(GOLDEN))) as reader:
        return reader.read_all().combine_chunks().to_batches()[0]


def write_parity(path: Path, model: PolicyNet, rows: pa.RecordBatch) -> None:
    """The learner's parity file, with zstd buffers so the fixture stays small."""
    batch = parity_batch(model, collate_batch(rows))
    options = ipc.IpcWriteOptions(compression="zstd")
    with ipc.new_stream(str(path), batch.schema, options=options) as writer:
        writer.write_batch(batch)


def main() -> None:
    torch.manual_seed(SEED)
    model = PolicyNet(TINY).eval()
    golden = read_golden()
    CHECKPOINT.mkdir(parents=True, exist_ok=True)
    export_onnx(model, CHECKPOINT / "policy.onnx")
    write_parity(CHECKPOINT / "parity.arrow", model, golden.slice(0, SAMPLE_ROWS))
    write_parity(CHECKPOINT / "golden.arrow", model, golden)
    with torch.no_grad():
        model.value_out.bias += PERTURBATION
    export_onnx(model, CHECKPOINT / "policy_perturbed.onnx")


if __name__ == "__main__":
    main()
