"""The parity gate on a row of a trained checkpoint, whose logits reach 40."""

import json

from golden import FIXTURES

from mtg_contract.parity import RowParity, Tolerance, compare_row

FIXTURE = FIXTURES / "parity_trained_row.json"


def _compare(logits_key: str, value_key: str) -> RowParity:
    row = json.loads(FIXTURE.read_text())
    return compare_row(
        row["expected_logits"],
        row[logits_key],
        row["expected_value"],
        row[value_key],
        Tolerance.from_spec(),
    )


def test_onnx_runtime_on_the_cpu_passes_a_trained_row() -> None:
    assert Tolerance.from_spec().passes(_compare("onnxruntime_cpu_logits", "onnxruntime_cpu_value"))


def test_tf32_matmuls_fail_a_trained_row_with_the_top_action_unchanged() -> None:
    tolerance = Tolerance.from_spec()
    parity = _compare("tf32_logits", "tf32_value")
    assert not tolerance.passes(parity)
    assert parity.kl <= tolerance.max_kl
    assert parity.top_agrees
