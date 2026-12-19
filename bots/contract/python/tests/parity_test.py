import math

import pytest

from mtg_contract.parity import Tolerance, compare_row

LOGITS = [1.0, 0.5, -2.0, 3.0]
SHIFT = 7.0
PERTURBATION = 1e-2


def test_identical_outputs_pass() -> None:
    tolerance = Tolerance.from_spec()
    row = compare_row(LOGITS, LOGITS, 0.25, 0.25, tolerance)
    assert row.max_abs_diff == 0.0
    assert tolerance.passes(row)


def test_a_shift_of_every_logit_passes() -> None:
    tolerance = Tolerance.from_spec()
    shifted = [logit + SHIFT for logit in LOGITS]
    assert tolerance.passes(compare_row(LOGITS, shifted, 0.25, 0.25, tolerance))


def test_a_perturbed_weight_fails() -> None:
    tolerance = Tolerance.from_spec()
    perturbed = [LOGITS[0], LOGITS[1] + PERTURBATION, *LOGITS[2:]]
    assert not tolerance.passes(compare_row(LOGITS, perturbed, 0.25, 0.25, tolerance))


def test_a_changed_top_action_fails_unless_the_top_two_are_close() -> None:
    tolerance = Tolerance(math.inf, math.inf, 1e-3)
    assert not compare_row(LOGITS, [1.0, 0.5, -2.0, 0.9], 0.0, 0.0, tolerance).top_agrees
    close = [1.0, 1.0005, -2.0, 0.0]
    flipped = [1.0005, 1.0, -2.0, 0.0]
    assert compare_row(close, flipped, 0.0, 0.0, tolerance).top_agrees


def test_rows_of_different_lengths_fail() -> None:
    with pytest.raises(ValueError, match="logits"):
        compare_row(LOGITS, LOGITS[:3], 0.0, 0.0, Tolerance.from_spec())
