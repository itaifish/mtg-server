"""A run with `torch.compile` on trains through the compiled wrapper and saves the raw module, so
its checkpoints restore into a run with the setting off as well as on."""

from dataclasses import replace
from pathlib import Path

import torch
from conftest import small_config

from mtg_learner.config import BcConfig, RunConfig, load_or_create
from mtg_learner.model import PolicyNet
from mtg_learner.runtime import build_runtime

COMPILED_PREFIX = "_orig_mod."
CPU = torch.device("cpu")


def test_a_compiled_runtime_keeps_the_raw_module_for_checkpoints() -> None:
    config = replace(small_config("compiled"), compile=True)
    runtime = build_runtime(config, CPU, BcConfig())
    assert isinstance(runtime.raw, PolicyNet)
    assert runtime.model is not runtime.raw
    assert not any(key.startswith(COMPILED_PREFIX) for key in runtime.raw.state_dict())


def test_a_raw_state_from_a_compiled_run_loads_into_an_uncompiled_one() -> None:
    compiled = build_runtime(replace(small_config("a"), compile=True), CPU, BcConfig())
    plain = build_runtime(small_config("b"), CPU, BcConfig())
    plain.raw.load_state_dict(compiled.raw.state_dict())
    for name, tensor in compiled.raw.state_dict().items():
        assert torch.equal(tensor, plain.raw.state_dict()[name])


def test_a_resumed_run_keeps_the_compile_setting_it_started_with(tmp_path: Path) -> None:
    path = tmp_path / "config.json"
    first = load_or_create(path, replace(small_config("run"), compile=True))
    again = load_or_create(path, small_config("run"))
    assert first.compile and again.compile
    assert RunConfig.from_json(path.read_text()).compile
