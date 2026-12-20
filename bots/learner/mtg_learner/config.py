"""Run configuration. `runs/<run-id>/config.json` pins every value of a run."""

from __future__ import annotations

import json
from dataclasses import asdict, dataclass, field, fields, replace
from pathlib import Path
from typing import Any, Self


@dataclass(frozen=True)
class ModelConfig:
    """The entity transformer of EXPERIMENT-1-SPEC.md, section 3."""

    d_model: int = 256
    layers: int = 4
    heads: int = 4
    feed_forward: int = 1024
    head_hidden: int = 256
    layer_norm_eps: float = 1e-5


@dataclass(frozen=True)
class PpoConfig:
    learning_rate: float = 3e-4
    adam_eps: float = 1e-5
    clip: float = 0.2
    epochs: int = 1
    minibatch: int = 4096
    update_batch: int = 131_072
    entropy_coef: float = 0.01
    value_coef: float = 0.5
    grad_clip: float = 0.5
    gamma: float = 1.0
    lam: float = 0.95
    rho_bar: float = 1.0
    c_bar: float = 1.0
    max_lag: int = 8
    advantage_eps: float = 1e-8


@dataclass(frozen=True)
class BcConfig:
    pass_batch: int = 131_072
    learning_rate: float = 3e-4
    adam_eps: float = 1e-5
    minibatch: int = 4096
    value_coef: float = 0.5
    grad_clip: float = 0.5


@dataclass(frozen=True)
class CheckpointConfig:
    interval_seconds: float = 900.0
    past_pool_games: int = 100_000
    milestones: tuple[tuple[int, str], ...] = (
        (1_000_000, "milestone-1M"),
        (2_000_000, "milestone-2M"),
    )
    poll_seconds: float = 10.0
    parity_rows: int = 256
    publish_every_updates: int = 1


@dataclass(frozen=True)
class RunConfig:
    run_id: str
    model: ModelConfig = field(default_factory=ModelConfig)
    ppo: PpoConfig = field(default_factory=PpoConfig)
    bc: BcConfig = field(default_factory=BcConfig)
    checkpoint: CheckpointConfig = field(default_factory=CheckpointConfig)
    seed: int = 0
    bf16: bool = True
    compile: bool = False
    # Padded row-tokens in one backward pass. A minibatch is split into backward passes of at
    # most this many rows times their widest token count, and their gradients add up before the
    # optimizer step, so the minibatch size stays a training choice and not a memory limit.
    # For the default model, autograd keeps about 55 KB per padded row-token in bf16 and 91 KB
    # in fp32 (measured on CPU). At those rates 131,072 row-tokens keep about 7 GB in bf16, and
    # one backward pass over a 4,096-row minibatch padded to 173 tokens would keep about 39 GB,
    # more than an L4's 24 GB.
    backward_tokens: int = 131_072

    def to_json(self) -> str:
        return json.dumps(asdict(self), indent=2, sort_keys=True)

    @classmethod
    def from_json(cls, text: str) -> Self:
        raw = json.loads(text)
        return cls(
            run_id=raw["run_id"],
            model=_section(ModelConfig, raw["model"]),
            ppo=_section(PpoConfig, raw["ppo"]),
            bc=_section(BcConfig, raw["bc"]),
            checkpoint=_checkpoint_section(raw["checkpoint"]),
            seed=raw["seed"],
            bf16=raw["bf16"],
            compile=raw["compile"],
            backward_tokens=raw.get("backward_tokens", cls.backward_tokens),
        )

    def write(self, path: Path) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(self.to_json())


def _section[T](kind: type[T], raw: dict[str, Any]) -> T:
    names = {entry.name for entry in fields(kind)}  # type: ignore[arg-type]
    unknown = set(raw) - names
    if unknown:
        raise ValueError(f"config.json has unknown {kind.__name__} keys {sorted(unknown)}")
    return kind(**raw)


def _checkpoint_section(raw: dict[str, Any]) -> CheckpointConfig:
    milestones = tuple((int(games), str(tag)) for games, tag in raw["milestones"])
    return _section(CheckpointConfig, raw | {"milestones": milestones})


OVERRIDE_SEPARATOR = "="
PATH_SEPARATOR = "."


def apply_overrides(config: RunConfig, pairs: list[str]) -> RunConfig:
    """Applies `section.key=value` pairs, with each value parsed as JSON.

    For example `ppo.update_batch=8192` or `checkpoint.interval_seconds=60`.
    """
    for pair in pairs:
        path, separator, text = pair.partition(OVERRIDE_SEPARATOR)
        section, dot, key = path.partition(PATH_SEPARATOR)
        if not separator or not dot:
            raise ValueError(f"{pair!r} is not section.key=value")
        current = getattr(config, section, None)
        if current is None or key not in {entry.name for entry in fields(current)}:
            raise ValueError(f"the run config has no {path!r}")
        value = json.loads(text)
        if isinstance(getattr(current, key), tuple):
            value = tuple(tuple(item) if isinstance(item, list) else item for item in value)
        config = replace(config, **{section: replace(current, **{key: value})})
    return config


def load_or_create(path: Path, fresh: RunConfig) -> RunConfig:
    """Reads the pinned config of a run that exists, and pins `fresh` for a new run.

    A run that already has a config keeps it, so a restart cannot change a hyperparameter
    in the middle of training.
    """
    if path.exists():
        pinned = RunConfig.from_json(path.read_text())
        if pinned.run_id != fresh.run_id:
            raise ValueError(f"{path} pins run {pinned.run_id!r}, not {fresh.run_id!r}")
        return pinned
    fresh.write(path)
    return fresh
