"""Grouping evaluation games into seed bundles by seat-cell, bundle number and players."""

from collections import defaultdict
from collections.abc import Iterable, Mapping
from dataclasses import dataclass

from mtg_eval.records import GameRecord
from mtg_eval.scores import SeatCell


@dataclass(frozen=True)
class Pairing:
    """Who holds each seat in one game of a bundle."""

    play_player: str
    draw_player: str


type Bundle = Mapping[Pairing, GameRecord]


class BundleError(ValueError):
    pass


def bundles_by_cell(
    records: Iterable[GameRecord],
) -> dict[SeatCell, dict[int, dict[Pairing, GameRecord]]]:
    """Seat-cell, then bundle number, then pairing. A repeated game is an error."""
    grouped: dict[SeatCell, dict[int, dict[Pairing, GameRecord]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for record in records:
        games = grouped[record.cell][record.bundle]
        pairing = Pairing(record.play_player, record.draw_player)
        if pairing in games:
            raise BundleError(
                f"seat-cell {record.cell.label()} bundle {record.bundle} has two "
                f"{pairing.play_player} v {pairing.draw_player} games"
            )
        games[pairing] = record
    return {cell: dict(by_bundle) for cell, by_bundle in grouped.items()}


def require(bundle: Bundle, pairing: Pairing, cell: SeatCell, number: int) -> GameRecord:
    game = bundle.get(pairing)
    if game is None:
        raise BundleError(
            f"seat-cell {cell.label()} bundle {number} has no "
            f"{pairing.play_player} v {pairing.draw_player} game"
        )
    return game
