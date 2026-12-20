"""The pool Elo ladder: fit, seed-bundle bootstrap intervals, display and residual matchups."""

from collections.abc import Callable, Iterable
from dataclasses import dataclass
from enum import Enum
from types import MappingProxyType
from typing import Final

import numpy as np
from numpy.typing import NDArray

from mtg_eval.elo.bradley_terry import Design, Matchup, Terms, build_design, fit
from mtg_eval.elo.scale import match_from_game, to_points, to_pool_elo
from mtg_eval.records import GameRecord
from mtg_eval.scores import Seat, SeatCell
from mtg_eval.scores import to_points as score_points

type Floats = NDArray[np.float64]
type Ints = NDArray[np.int64]


@dataclass(frozen=True)
class _LadderConstants:
    resamples: int = 1_000
    confidence: float = 0.95
    seed: int = 0


LADDER: Final = _LadderConstants()


class RateScale(Enum):
    """Game-1 results convert to match rates before the fit. Best-of-three results fit as is."""

    GAME_ONE = "game_one"
    MATCH = "match"


def _identity(rates: Floats) -> Floats:
    return rates


TO_MATCH_RATE: Final[MappingProxyType[RateScale, Callable[[Floats], Floats]]] = MappingProxyType(
    {RateScale.GAME_ONE: match_from_game, RateScale.MATCH: _identity}
)


@dataclass(frozen=True)
class Rating:
    """Elo points with an interval. Skills are pool Elo; deck and seat terms are gaps."""

    value: float
    low: float
    high: float


@dataclass(frozen=True)
class Ladder:
    players: dict[str, Rating]
    decks: dict[int, Rating]
    seat: Rating
    residuals: dict[SeatCell, float]
    games: int
    resamples: int


@dataclass(frozen=True)
class _Games:
    design: Design
    matchup_index: Ints
    scores: Floats
    cluster_index: Ints
    clusters: int


def _games(records: Iterable[GameRecord], anchor: str) -> _Games:
    rows = [row for row in records if not row.faulted]
    if not rows:
        raise ValueError("a ladder needs at least one game without an oracle fault")
    matchups = [
        Matchup(row.play_player, row.play_deck, row.draw_player, row.draw_deck) for row in rows
    ]
    design = build_design(matchups, anchor)
    position = {matchup: index for index, matchup in enumerate(design.matchups)}
    cluster_keys = [(row.eval_id, row.cell, row.bundle) for row in rows]
    cluster_position = {key: index for index, key in enumerate(dict.fromkeys(cluster_keys))}
    return _Games(
        design=design,
        matchup_index=np.array([position[matchup] for matchup in matchups], dtype=np.int64),
        scores=np.array([row.score(Seat.PLAY) for row in rows], dtype=np.float64),
        cluster_index=np.array([cluster_position[key] for key in cluster_keys], dtype=np.int64),
        clusters=len(cluster_position),
    )


def _aggregate(games: _Games, weights: Floats, scale: RateScale) -> tuple[Floats, Floats]:
    size = len(games.design.matchups)
    counts = np.bincount(games.matchup_index, weights, minlength=size)
    wins = np.bincount(games.matchup_index, weights * games.scores, minlength=size)
    rates = np.divide(wins, counts, out=np.zeros(size), where=counts > 0)
    return counts, TO_MATCH_RATE[scale](rates)


def _interval(point: Floats, draws: Floats, confidence: float) -> Rating:
    tail = (1 - confidence) / 2
    low, high = np.quantile(draws, [tail, 1 - tail])
    return Rating(float(point), float(low), float(high))


def _residuals(
    games: _Games, counts: Floats, rates: Floats, parameters: Floats
) -> dict[SeatCell, float]:
    fitted = games.design.probabilities(parameters)
    observed: dict[SeatCell, float] = {}
    weight: dict[SeatCell, float] = {}
    for matchup, count, rate, probability in zip(
        games.design.matchups, counts, rates, fitted, strict=True
    ):
        cell = SeatCell(matchup.play_deck, matchup.draw_deck)
        observed[cell] = observed.get(cell, 0.0) + float(count) * float(rate - probability)
        weight[cell] = weight.get(cell, 0.0) + float(count)
    return {cell: score_points(observed[cell] / weight[cell]) for cell in sorted(observed)}


def _flatten(terms: Terms) -> Floats:
    return np.array([*terms.skills.values(), *terms.decks.values(), terms.seat])


@dataclass(frozen=True)
class LadderOptions:
    scale: RateScale = RateScale.GAME_ONE
    resamples: int = LADDER.resamples
    confidence: float = LADDER.confidence
    seed: int = LADDER.seed


def fit_ladder(
    records: Iterable[GameRecord], anchor: str, options: LadderOptions | None = None
) -> Ladder:
    """Point fit plus percentile intervals from resampling seed bundles with replacement.

    A game with an oracle fault is left out, since it was neither won nor lost.

    A seed bundle is one seat-cell and bundle number of one evaluation, so the seat-swapped games
    on one seed move together.
    """
    settings = LadderOptions() if options is None else options
    scale, resamples, confidence = settings.scale, settings.resamples, settings.confidence
    generator = np.random.default_rng(settings.seed)
    games = _games(records, anchor)
    counts, rates = _aggregate(games, np.ones(games.scores.size), scale)
    point = fit(games.design, counts, rates)
    terms = games.design.unpack(point)
    draws = np.empty((resamples, _flatten(terms).size))
    for index in range(resamples):
        cluster_weights = generator.multinomial(
            games.clusters, np.full(games.clusters, 1 / games.clusters)
        ).astype(np.float64)
        sample_counts, sample_rates = _aggregate(games, cluster_weights[games.cluster_index], scale)
        draws[index] = _flatten(
            games.design.unpack(fit(games.design, sample_counts, sample_rates, start=point))
        )
    skills = list(terms.skills)
    decks = list(terms.decks)
    columns = {name: column for column, name in enumerate(skills)}
    deck_columns = {deck: len(skills) + column for column, deck in enumerate(decks)}
    return Ladder(
        players={
            player: _interval(
                to_pool_elo(terms.skills[player]),
                to_pool_elo(draws[:, columns[player]]),
                confidence,
            )
            for player in skills
        },
        decks={
            deck: _interval(
                to_points(terms.decks[deck]),
                to_points(draws[:, deck_columns[deck]]),
                confidence,
            )
            for deck in decks
        },
        seat=_interval(to_points(terms.seat), to_points(draws[:, -1]), confidence),
        residuals=_residuals(games, counts, rates, point),
        games=int(games.scores.size),
        resamples=resamples,
    )
