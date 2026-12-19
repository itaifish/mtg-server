"""Maximum-likelihood Bradley-Terry fit with a skill term per bot version, a deck term per deck
and a seat term (BOT-TRAINING-PLAN.md, "Our ladder").

`P(a beats b) = logistic((skill_a + deck_A) - (skill_b + deck_B) + seat)`, where `a` holds the
play seat. The anchor's skill is 0 and the deck terms sum to 0, which makes the fit unique.
"""

from collections.abc import Sequence
from dataclasses import dataclass
from typing import Final

import numpy as np
from numpy.typing import NDArray
from scipy import optimize, special

type Floats = NDArray[np.float64]


@dataclass(frozen=True)
class _FitConstants:
    # A tiny ridge keeps the fit finite when one player wins every game against another.
    ridge: float = 1e-6
    tolerance: float = 1e-10
    max_iterations: int = 1_000
    seat_terms: int = 1


FIT: Final = _FitConstants()


@dataclass(frozen=True, order=True)
class Matchup:
    play_player: str
    play_deck: int
    draw_player: str
    draw_deck: int


@dataclass(frozen=True)
class Terms:
    """Natural log-odds units."""

    skills: dict[str, float]
    decks: dict[int, float]
    seat: float


@dataclass(frozen=True)
class Design:
    anchor: str
    players: tuple[str, ...]
    decks: tuple[int, ...]
    matchups: tuple[Matchup, ...]
    matrix: Floats

    @property
    def free_players(self) -> tuple[str, ...]:
        return tuple(player for player in self.players if player != self.anchor)

    def unpack(self, parameters: Floats) -> Terms:
        free = self.free_players
        skills = {self.anchor: 0.0} | {
            player: float(parameters[index]) for index, player in enumerate(free)
        }
        deck_values = parameters[len(free) : len(free) + len(self.decks) - 1]
        decks = {
            deck: float(value) for deck, value in zip(self.decks[:-1], deck_values, strict=True)
        }
        decks[self.decks[-1]] = -float(deck_values.sum())
        return Terms(skills, decks, float(parameters[-1]))

    def probabilities(self, parameters: Floats) -> Floats:
        return special.expit(self.matrix @ parameters)


def build_design(matchups: Sequence[Matchup], anchor: str) -> Design:
    ordered = tuple(sorted(set(matchups)))
    players = tuple(sorted({m.play_player for m in ordered} | {m.draw_player for m in ordered}))
    if anchor not in players:
        raise ValueError(f"the anchor {anchor!r} plays no game")
    decks = tuple(sorted({m.play_deck for m in ordered} | {m.draw_deck for m in ordered}))
    free = [player for player in players if player != anchor]
    player_column = {player: index for index, player in enumerate(free)}
    deck_offset = len(free)
    free_decks = len(decks) - 1
    deck_column = {deck: deck_offset + index for index, deck in enumerate(decks[:-1])}
    matrix = np.zeros((len(ordered), len(free) + free_decks + FIT.seat_terms))
    for row, matchup in enumerate(ordered):
        for player, sign in ((matchup.play_player, 1.0), (matchup.draw_player, -1.0)):
            if player in player_column:
                matrix[row, player_column[player]] += sign
        for deck, sign in ((matchup.play_deck, 1.0), (matchup.draw_deck, -1.0)):
            if deck in deck_column:
                matrix[row, deck_column[deck]] += sign
            else:
                matrix[row, deck_offset : deck_offset + free_decks] -= sign
        matrix[row, -1] = 1.0
    return Design(anchor, players, decks, ordered, matrix)


def fit(design: Design, games: Floats, rates: Floats, start: Floats | None = None) -> Floats:
    """Weighted logistic likelihood: matchup i counts `games[i]` times at success rate
    `rates[i]`."""

    def objective(parameters: Floats) -> tuple[float, Floats]:
        logits = design.matrix @ parameters
        log_p = -np.logaddexp(0.0, -logits)
        log_q = -np.logaddexp(0.0, logits)
        loss = -float(np.sum(games * (rates * log_p + (1 - rates) * log_q)))
        loss += FIT.ridge * float(parameters @ parameters)
        residual = games * (special.expit(logits) - rates)
        gradient = design.matrix.T @ residual + 2 * FIT.ridge * parameters
        return loss, gradient

    initial = np.zeros(design.matrix.shape[1]) if start is None else start
    result = optimize.minimize(
        objective,
        initial,
        jac=True,
        method="L-BFGS-B",
        options={"maxiter": FIT.max_iterations, "gtol": FIT.tolerance, "ftol": FIT.tolerance},
    )
    return np.asarray(result.x, dtype=np.float64)
