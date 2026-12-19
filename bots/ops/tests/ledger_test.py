from pathlib import Path

from mtg_ops.ledger import Active, Ledger
from mtg_ops.steps import PROBES, StepId
from tests.fakes import START


def test_spend_keeps_one_entry_per_step_and_the_highest_for_probes(tmp_path: Path) -> None:
    ledger = Ledger(tmp_path)
    ledger.record_spend(StepId.PROBES, 95.0)
    ledger.record_spend(StepId.PROBES, 97.5)
    ledger.record_spend(StepId.CLONE, 20.0)
    assert ledger.spend() == [{"step": "6a", "cumulative": 97.5}, {"step": "3", "cumulative": 20.0}]


def test_active_round_trips(tmp_path: Path) -> None:
    ledger = Ledger(tmp_path)
    ledger.set_active(Active(StepId.PROBES, START, PROBES[2].name))
    assert ledger.active() == Active(StepId.PROBES, START, PROBES[2].name)
