"""Gathers result files and shards into the Experiment 1 report."""

from collections import Counter
from collections.abc import Sequence
from dataclasses import dataclass

from mtg_eval.elo.ladder import Ladder, LadderOptions, fit_ladder
from mtg_eval.intervals import clopper_pearson
from mtg_eval.paired import Estimate
from mtg_eval.probes import probe_gain
from mtg_eval.records import GameRecord, read_records
from mtg_eval.report.kill_rules import (
    FaultCounts,
    RuleResult,
    SideGains,
    probe_rule,
    safety_rule,
    spend_rule,
    unit_cost_rule,
    uplift_rule,
)
from mtg_eval.report.manifest import (
    Manifest,
    ProbeEntry,
    ProbeRun,
    load_actor_faults,
    load_spend,
    load_tests,
    load_unit_costs,
)
from mtg_eval.report.shards import SeatKey, ShardCounts, count_shards
from mtg_eval.scores import SeatCell
from mtg_eval.uplift import Uplift, uplift


@dataclass(frozen=True)
class TimeoutRow:
    """Timeouts in one seat-cell, or one seat of it, with the exact 95% upper bound."""

    label: str
    trials: int
    timeouts: int

    @property
    def rate(self) -> float:
        return self.timeouts / self.trials

    @property
    def upper(self) -> float:
        return clopper_pearson.upper_bound(self.timeouts, self.trials)

    @property
    def passes(self) -> bool:
        return clopper_pearson.passes(self.timeouts, self.trials)


@dataclass(frozen=True)
class ProbeRow:
    side: str
    at_1m: Estimate | None
    at_2m: Estimate


@dataclass(frozen=True)
class Report:
    eval_id: str
    rules: tuple[RuleResult, ...]
    uplift: tuple[Uplift, ...]
    probes: tuple[ProbeRow, ...]
    eval_timeouts: tuple[TimeoutRow, ...]
    shard_timeouts: tuple[TimeoutRow, ...]
    faults: FaultCounts
    ladder: Ladder | None


def _gain(records: Sequence[GameRecord], entry: ProbeEntry, run: ProbeRun) -> Estimate:
    return probe_gain(records, entry.side, run.probe, run.main).gain.points()


def _eval_timeouts(records: Sequence[GameRecord]) -> tuple[TimeoutRow, ...]:
    games: Counter[SeatCell] = Counter(record.cell for record in records)
    timeouts: Counter[SeatCell] = Counter(record.cell for record in records if record.timed_out)
    return tuple(TimeoutRow(cell.label(), games[cell], timeouts[cell]) for cell in sorted(games))


def _shard_timeouts(counts: ShardCounts) -> tuple[TimeoutRow, ...]:
    def order(key: SeatKey) -> tuple[SeatCell, int]:
        return key.cell, key.seat.value

    return tuple(
        TimeoutRow(
            f"{key.cell.label()} {key.seat.name.lower()}",
            counts.episodes[key],
            counts.turn_caps[key],
        )
        for key in sorted(counts.episodes, key=order)
    )


def _eval_faults(records: Sequence[GameRecord]) -> FaultCounts:
    return FaultCounts(
        sum(record.decisions for record in records),
        sum(record.refusals for record in records),
        sum(record.oracle_faults for record in records),
    )


def build_report(manifest: Manifest) -> Report:
    records = [r for r in read_records(manifest.results) if r.eval_id == manifest.eval_id]
    shard_counts = count_shards(manifest.shards)
    actor = (
        FaultCounts(0, 0, 0)
        if manifest.actor_faults is None
        else load_actor_faults(manifest.actor_faults)
    )
    faults = _eval_faults(records) + actor + FaultCounts(shard_counts.decisions, 0, 0)
    uplifts = (
        tuple(uplift(records, manifest.uplift.pilot, manifest.uplift.baseline))
        if manifest.uplift is not None
        else ()
    )
    probes = tuple(
        ProbeRow(
            entry.side.label(),
            None if entry.at_1m is None else _gain(records, entry, entry.at_1m),
            _gain(records, entry, entry.at_2m),
        )
        for entry in manifest.probes
    )
    rules = (
        unit_cost_rule(
            None if manifest.unit_costs is None else load_unit_costs(manifest.unit_costs)
        ),
        uplift_rule(uplifts),
        probe_rule(
            [
                SideGains(row.side, None if row.at_1m is None else row.at_1m.mean, row.at_2m.mean)
                for row in probes
            ]
        ),
        spend_rule([] if manifest.spend is None else load_spend(manifest.spend)),
        safety_rule({} if manifest.tests is None else load_tests(manifest.tests), faults),
    )
    ladder = (
        None
        if manifest.elo is None
        else fit_ladder(
            records, manifest.elo.anchor, LadderOptions(resamples=manifest.elo.resamples)
        )
    )
    return Report(
        eval_id=manifest.eval_id,
        rules=rules,
        uplift=uplifts,
        probes=probes,
        eval_timeouts=_eval_timeouts(records),
        shard_timeouts=_shard_timeouts(shard_counts),
        faults=faults,
        ladder=ladder,
    )
