from pathlib import Path

import pytest

from mtg_learner.config import RunConfig, apply_overrides, load_or_create

UPDATE_BATCH = 8192
INTERVAL = 60
MINIBATCH = 128


def test_the_config_round_trips_through_json() -> None:
    config = RunConfig(run_id="r1")
    assert RunConfig.from_json(config.to_json()) == config


def test_the_spec_values_are_the_defaults() -> None:
    ppo = RunConfig(run_id="r1").ppo
    assert (ppo.learning_rate, ppo.clip, ppo.epochs, ppo.minibatch) == (3e-4, 0.2, 1, 4096)
    assert (ppo.entropy_coef, ppo.value_coef, ppo.grad_clip) == (0.01, 0.5, 0.5)
    assert (ppo.gamma, ppo.lam, ppo.rho_bar, ppo.c_bar, ppo.max_lag) == (1.0, 0.95, 1.0, 1.0, 8)


def test_overrides_set_nested_values_and_reject_unknown_keys() -> None:
    config = apply_overrides(
        RunConfig(run_id="r1"),
        [f"ppo.update_batch={UPDATE_BATCH}", f"checkpoint.interval_seconds={INTERVAL}"],
    )
    assert config.ppo.update_batch == UPDATE_BATCH
    assert config.checkpoint.interval_seconds == INTERVAL
    with pytest.raises(ValueError, match=r"no 'ppo\.nope'"):
        apply_overrides(config, ["ppo.nope=1"])


def test_a_restarted_run_keeps_its_pinned_config(tmp_path: Path) -> None:
    path = tmp_path / "config.json"
    pinned = load_or_create(
        path, apply_overrides(RunConfig(run_id="r1"), [f"ppo.minibatch={MINIBATCH}"])
    )
    again = load_or_create(path, RunConfig(run_id="r1"))
    assert again == pinned and again.ppo.minibatch == MINIBATCH
    with pytest.raises(ValueError, match="pins run"):
        load_or_create(path, RunConfig(run_id="other"))
