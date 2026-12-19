"""The report manifest and the JSON input files it names. Paths are relative to the manifest."""

import json
from dataclasses import dataclass
from enum import StrEnum
from pathlib import Path
from typing import Any

from mtg_eval.probes import ProbeSide
from mtg_eval.report.kill_rules import FaultCounts, StepSpend
from mtg_eval.report.unit_cost import UnitCosts


class Key(StrEnum):
    EVAL_ID = "eval_id"
    PILOT = "pilot"
    BASELINE = "baseline"
    RESULTS = "results"
    SHARDS = "shards"
    UNIT_COSTS = "unit_costs"
    SPEND = "spend"
    TESTS = "tests"
    ACTOR_FAULTS = "actor_faults"
    PROBES = "probes"
    PROBE_DECK = "probe_deck"
    OTHER_DECK = "other_deck"
    AT_1M = "at_1m"
    AT_2M = "at_2m"
    PROBE = "probe"
    MAIN = "main"
    ELO = "elo"
    ANCHOR = "anchor"
    RESAMPLES = "resamples"
    STEP = "step"
    CUMULATIVE = "cumulative"
    REFUSALS = "refusals"
    ORACLE_FAULTS = "oracle_faults"
    DECISIONS = "decisions"
    TRAINED = "trained"
    INFERRED = "inferred"
    CORE_GAMES = "core_games"
    GPU_PRICE = "gpu_price"
    CORE_PRICE = "core_price"


@dataclass(frozen=True)
class ProbeRun:
    probe: str
    main: str


@dataclass(frozen=True)
class ProbeEntry:
    side: ProbeSide
    at_1m: ProbeRun | None
    at_2m: ProbeRun


@dataclass(frozen=True)
class EloRequest:
    anchor: str
    resamples: int


@dataclass(frozen=True)
class Comparison:
    pilot: str
    baseline: str


@dataclass(frozen=True)
class Manifest:
    eval_id: str
    uplift: Comparison | None
    results: tuple[Path, ...]
    shards: tuple[Path, ...]
    unit_costs: Path | None
    spend: Path | None
    tests: Path | None
    actor_faults: Path | None
    probes: tuple[ProbeEntry, ...]
    elo: EloRequest | None


def _read(path: Path) -> Any:  # noqa: ANN401
    return json.loads(path.read_text())


def _path(base: Path, raw: dict[str, Any], key: Key) -> Path | None:
    value = raw.get(key)
    return None if value is None else base / str(value)


def _paths(base: Path, raw: dict[str, Any], key: Key) -> tuple[Path, ...]:
    return tuple(base / str(value) for value in raw.get(key, []))


def _run(raw: dict[str, Any] | None) -> ProbeRun | None:
    return None if raw is None else ProbeRun(str(raw[Key.PROBE]), str(raw[Key.MAIN]))


def _probe(raw: dict[str, Any]) -> ProbeEntry:
    at_2m = _run(raw[Key.AT_2M])
    if at_2m is None:
        raise ValueError("a probe entry needs its 2M run")
    side = ProbeSide(int(raw[Key.PROBE_DECK]), int(raw[Key.OTHER_DECK]))
    return ProbeEntry(side, _run(raw.get(Key.AT_1M)), at_2m)


def load_manifest(path: Path) -> Manifest:
    raw: dict[str, Any] = _read(path)
    base = path.parent
    pilot, baseline = raw.get(Key.PILOT), raw.get(Key.BASELINE)
    if (pilot is None) != (baseline is None):
        raise ValueError("the manifest needs both pilot and baseline, or neither")
    elo = raw.get(Key.ELO)
    return Manifest(
        eval_id=str(raw[Key.EVAL_ID]),
        uplift=None if pilot is None else Comparison(str(pilot), str(baseline)),
        results=_paths(base, raw, Key.RESULTS),
        shards=_paths(base, raw, Key.SHARDS),
        unit_costs=_path(base, raw, Key.UNIT_COSTS),
        spend=_path(base, raw, Key.SPEND),
        tests=_path(base, raw, Key.TESTS),
        actor_faults=_path(base, raw, Key.ACTOR_FAULTS),
        probes=tuple(_probe(entry) for entry in raw.get(Key.PROBES, [])),
        elo=None if elo is None else EloRequest(str(elo[Key.ANCHOR]), int(elo[Key.RESAMPLES])),
    )


def load_unit_costs(path: Path) -> UnitCosts:
    raw = _read(path)
    return UnitCosts(
        decisions=float(raw[Key.DECISIONS]),
        trained=float(raw[Key.TRAINED]),
        inferred=float(raw[Key.INFERRED]),
        core_games=float(raw[Key.CORE_GAMES]),
        gpu_price=float(raw[Key.GPU_PRICE]),
        core_price=float(raw[Key.CORE_PRICE]),
    )


def load_spend(path: Path) -> list[StepSpend]:
    return [StepSpend(str(entry[Key.STEP]), float(entry[Key.CUMULATIVE])) for entry in _read(path)]


def load_tests(path: Path) -> dict[str, bool]:
    raw = _read(path)
    if not all(isinstance(value, bool) for value in raw.values()):
        raise ValueError(f"{path} must map each test name to true or false")
    return {str(name): value for name, value in raw.items()}


def load_actor_faults(path: Path) -> FaultCounts:
    """Actor refusals and oracle faults. Their decisions are the shard rows, counted elsewhere."""
    raw = _read(path)
    return FaultCounts(0, int(raw[Key.REFUSALS]), int(raw[Key.ORACLE_FAULTS]))
