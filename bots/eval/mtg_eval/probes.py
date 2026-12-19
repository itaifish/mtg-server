"""Best-response probe gains from paired seed bundles (Experiment 1 spec, section 1).

A probe plays its deck in each seat it can take against the frozen main pilot. Its baseline is
the main pilot against itself on the same seed. The gain is the mean paired score difference,
pooled over the probe's seats.
"""

from collections.abc import Iterable
from dataclasses import dataclass

import numpy as np
from numpy.typing import NDArray

from mtg_eval.bundles import Pairing, bundles_by_cell, require
from mtg_eval.paired import Estimate, t_interval
from mtg_eval.records import GameRecord
from mtg_eval.scores import Seat, SeatCell


@dataclass(frozen=True)
class ProbeSeat:
    cell: SeatCell
    seat: Seat


@dataclass(frozen=True)
class ProbeSide:
    """`BR(probe_deck)` in the unordered cell {probe_deck, other_deck}."""

    probe_deck: int
    other_deck: int

    @property
    def seats(self) -> tuple[ProbeSeat, ...]:
        """A mirror side takes both seats of its seat-cell. A non-mirror side takes the play seat
        of (probe, other) and the draw seat of (other, probe)."""
        return (
            ProbeSeat(SeatCell(self.probe_deck, self.other_deck), Seat.PLAY),
            ProbeSeat(SeatCell(self.other_deck, self.probe_deck), Seat.DRAW),
        )

    def label(self) -> str:
        return f"BR({self.probe_deck})in{{{self.probe_deck},{self.other_deck}}}"


@dataclass(frozen=True)
class ProbeGain:
    side: ProbeSide
    gain: Estimate
    differences: dict[ProbeSeat, NDArray[np.float64]]


def _pairing(seat: Seat, probe: str, main: str) -> Pairing:
    return Pairing(probe, main) if seat is Seat.PLAY else Pairing(main, probe)


def probe_gain(records: Iterable[GameRecord], side: ProbeSide, probe: str, main: str) -> ProbeGain:
    """Every bundle of a probe seat must hold the probe game and the main-against-main game."""
    by_cell = bundles_by_cell(records)
    baseline = Pairing(main, main)
    differences: dict[ProbeSeat, NDArray[np.float64]] = {}
    for probe_seat in side.seats:
        bundles = by_cell.get(probe_seat.cell, {})
        pairing = _pairing(probe_seat.seat, probe, main)
        values = [
            require(bundle, pairing, probe_seat.cell, number).score(probe_seat.seat)
            - require(bundle, baseline, probe_seat.cell, number).score(probe_seat.seat)
            for number, bundle in sorted(bundles.items())
            if pairing in bundle
        ]
        differences[probe_seat] = np.asarray(values, dtype=np.float64)
    pooled = np.concatenate(list(differences.values()))
    return ProbeGain(side, t_interval(pooled), differences)
