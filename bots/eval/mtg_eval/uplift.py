"""Pilot uplift over a baseline bot from paired seed bundles (Experiment 1 spec, section 1).

Bundle b plays three games on one seed: the pilot in both seats (A), the baseline on the play
against the pilot (Bp), and the pilot against the baseline on the draw (Bd). The bundle's uplift
is `((A_play - Bp_play) + (A_draw - Bd_draw)) / 2`.
"""

from collections.abc import Iterable
from dataclasses import dataclass

import numpy as np

from mtg_eval.bundles import Pairing, bundles_by_cell, require
from mtg_eval.paired import Estimate, t_interval
from mtg_eval.records import GameRecord
from mtg_eval.scores import Seat, SeatCell


@dataclass(frozen=True)
class Uplift:
    """Score units. `both` is the spec's uplift, and each seat alone is reported beside it."""

    cell: SeatCell
    both: Estimate
    play: Estimate
    draw: Estimate


def uplift(records: Iterable[GameRecord], pilot: str, baseline: str) -> list[Uplift]:
    """One uplift per seat-cell, with 95% paired t intervals over bundles.

    A bundle with none of the three games belongs to another evaluation and is skipped. A bundle
    with some but not all of them is an error.
    """
    pilot_both = Pairing(pilot, pilot)
    baseline_play = Pairing(baseline, pilot)
    baseline_draw = Pairing(pilot, baseline)
    arms = {pilot_both, baseline_play, baseline_draw}
    results: list[Uplift] = []
    for cell, bundles in sorted(bundles_by_cell(records).items()):
        play_diffs: list[float] = []
        draw_diffs: list[float] = []
        for number, bundle in sorted(bundles.items()):
            if not arms & bundle.keys():
                continue
            a = require(bundle, pilot_both, cell, number)
            bp = require(bundle, baseline_play, cell, number)
            bd = require(bundle, baseline_draw, cell, number)
            play_diffs.append(a.score(Seat.PLAY) - bp.score(Seat.PLAY))
            draw_diffs.append(a.score(Seat.DRAW) - bd.score(Seat.DRAW))
        if not play_diffs:
            continue
        play = np.asarray(play_diffs)
        draw = np.asarray(draw_diffs)
        results.append(
            Uplift(cell, t_interval((play + draw) / 2), t_interval(play), t_interval(draw))
        )
    return results
