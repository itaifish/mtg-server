from pathlib import Path

from mtg_toy.checks import Check, actor_checks, learner_checks, partial_files, share_at_most


def by_name(checks: list[Check]) -> dict[str, Check]:
    return {check.name: check for check in checks}


def test_clean_actor_records_pass() -> None:
    records = [{"EpisodesWritten": 200.0, "BcUnmappable": 2.0}]
    checks = by_name(actor_checks(records, bc_drop_limit=0.05))
    assert all(check.passed for check in checks.values())
    assert checks["BcUnmappableGameShare"].value == 2 / 102


def test_one_env_fault_fails() -> None:
    checks = by_name(actor_checks([{"EnvFault": 1.0, "EpisodesWritten": 2.0}], 0.05))
    assert not checks["EnvFault"].passed
    assert checks["EnvFault"].value == 1


def test_too_many_unmappable_games_fail() -> None:
    checks = by_name(actor_checks([{"EpisodesWritten": 18.0, "BcUnmappable": 1.0}], 0.05))
    assert not checks["BcUnmappableGameShare"].passed


def test_learner_rejections_and_lag() -> None:
    clean = by_name(learner_checks([{"EpisodesAccepted": 90.0, "StaleEpisodesDropped": 10.0}], 0.5))
    assert all(check.passed for check in clean.values())
    assert clean["StaleEpisodeShare"].value == 0.1
    rejected = by_name(learner_checks([{"RejectedShardsSchema": 1.0}], 0.5))
    assert not rejected["RejectedShardsSchema"].passed


def test_an_empty_share_passes() -> None:
    assert share_at_most("Share", 0, 0, 0.1).passed


def test_a_leftover_partial_file_fails(tmp_path: Path) -> None:
    assert partial_files(tmp_path / "missing").passed
    (tmp_path / "2026" / "12" / "19").mkdir(parents=True)
    (tmp_path / "2026" / "12" / "19" / "a-1.arrows").write_bytes(b"")
    assert partial_files(tmp_path).passed
    (tmp_path / "2026" / "12" / "19" / "a-2.partial").write_bytes(b"")
    assert not partial_files(tmp_path).passed
