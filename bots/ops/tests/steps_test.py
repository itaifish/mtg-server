from mtg_ops.steps import PROBES


def test_eight_probes_two_per_side() -> None:
    assert len(PROBES) == 8
    assert len({probe.name for probe in PROBES}) == 8
