"""One seat's trajectory through one game, mirroring `episode.rs`."""

import re
from dataclasses import dataclass
from typing import ClassVar

from mtg_contract.labels import PrivilegedLabels
from mtg_contract.sampling import to_float32
from mtg_contract.spec import spec
from mtg_contract.tensors import ObsRow

CHECKPOINT_PATTERN = re.compile(r"^(?P<run_id>.+)-u(?P<update>\d{8,})$")
CHECKPOINT_UPDATE_DIGITS = 8
MIN_CANDIDATES = 2
LABEL_PATTERN = re.compile(r"^[A-Za-z0-9._-]+$")
CHECKPOINT_OPPONENT = "checkpoint"
BOT_OPPONENT = "bot"
OPPONENT_SEPARATOR = ":"
BOT_VERSION_SEPARATOR = "@"
MIN_REWARD = -1.0
MAX_REWARD = 1.0
DRAW_REWARD = 0.0


@dataclass(frozen=True)
class CheckpointId:
    """`<run-id>-u<update>`. The update number is the checkpoint's `policy_version`."""

    run_id: str
    update: int

    def __post_init__(self) -> None:
        if not self.run_id or self.update < 0:
            raise ValueError(f"{self} is not <run-id>-u<8-digit update>")

    def __str__(self) -> str:
        return f"{self.run_id}-u{self.update:0{CHECKPOINT_UPDATE_DIGITS}d}"

    @property
    def policy_version(self) -> int:
        return self.update

    @classmethod
    def parse(cls, text: str) -> "CheckpointId":
        match = CHECKPOINT_PATTERN.match(text)
        if match is None:
            raise ValueError(f"{text!r} is not <run-id>-u<8-digit update>")
        checkpoint = cls(match["run_id"], int(match["update"]))
        if str(checkpoint) != text:
            raise ValueError(f"{text!r} is not <run-id>-u<8-digit update>")
        return checkpoint


@dataclass(frozen=True)
class CheckpointOpponent:
    checkpoint: CheckpointId

    def __str__(self) -> str:
        return f"{CHECKPOINT_OPPONENT}{OPPONENT_SEPARATOR}{self.checkpoint}"


@dataclass(frozen=True)
class BotOpponent:
    name: str
    version: str

    def __post_init__(self) -> None:
        if not LABEL_PATTERN.match(self.name) or not LABEL_PATTERN.match(self.version):
            raise ValueError(f"{self.name!r}@{self.version!r} is not a bot name and version")

    def __str__(self) -> str:
        return f"{BOT_OPPONENT}{OPPONENT_SEPARATOR}{self.name}{BOT_VERSION_SEPARATOR}{self.version}"


type Opponent = CheckpointOpponent | BotOpponent


def parse_opponent(text: str) -> Opponent:
    """`checkpoint:<checkpoint-id>` or `bot:<name>@<version>`."""
    kind, separator, value = text.partition(OPPONENT_SEPARATOR)
    if separator and kind == CHECKPOINT_OPPONENT:
        return CheckpointOpponent(CheckpointId.parse(value))
    name, at, version = value.partition(BOT_VERSION_SEPARATOR)
    if separator and kind == BOT_OPPONENT and at:
        return BotOpponent(name, version)
    raise ValueError(f"{text!r} is not checkpoint:<checkpoint-id> or bot:<name>@<version>")


@dataclass(frozen=True)
class EpisodeEnd:
    """Both kinds of end are terminal for value targets. The turn cap is a draw.

    `reward` is the seat's reward on the last row. The value head ends in a tanh, so a reward
    outside `[MIN_REWARD, MAX_REWARD]` is a target the network cannot reach.
    """

    reward: float
    terminal: bool

    WIN: ClassVar["EpisodeEnd"]
    LOSS: ClassVar["EpisodeEnd"]
    DRAW: ClassVar["EpisodeEnd"]
    TURN_CAP: ClassVar["EpisodeEnd"]

    def __post_init__(self) -> None:
        in_range = MIN_REWARD <= self.reward <= MAX_REWARD
        if not in_range or (self.turn_cap and self.reward != DRAW_REWARD):
            raise ValueError(
                f"reward {self.reward}, terminal {self.terminal} and turn_cap {self.turn_cap} "
                "are not a valid end"
            )

    @property
    def turn_cap(self) -> bool:
        return not self.terminal

    @classmethod
    def from_flags(cls, reward: float, terminal: bool, turn_cap: bool) -> "EpisodeEnd":
        if terminal == turn_cap:
            raise ValueError(
                f"reward {reward}, terminal {terminal} and turn_cap {turn_cap} are not a valid end"
            )
        return cls(reward, terminal)


EpisodeEnd.WIN = EpisodeEnd(MAX_REWARD, True)
EpisodeEnd.LOSS = EpisodeEnd(MIN_REWARD, True)
EpisodeEnd.DRAW = EpisodeEnd(DRAW_REWARD, True)
EpisodeEnd.TURN_CAP = EpisodeEnd(DRAW_REWARD, False)


@dataclass(frozen=True)
class Decision:
    game_step: int
    turn: int
    kind: int
    obs: ObsRow
    action: int

    def __post_init__(self) -> None:
        if self.kind == 0:
            raise ValueError("a decision needs a decision_kind other than none")
        spec().name("decision_kind", self.kind)
        if len(self.obs.candidates) < MIN_CANDIDATES:
            raise ValueError("a trajectory decision needs at least two candidates")
        if not 0 <= self.action < len(self.obs.candidates):
            raise ValueError(f"action {self.action} is not one of the candidates")


@dataclass(frozen=True)
class PolicyStep:
    decision: Decision
    logp: float
    value: float | None

    def __post_init__(self) -> None:
        object.__setattr__(self, "logp", to_float32(self.logp))
        if self.value is not None:
            object.__setattr__(self, "value", to_float32(self.value))


@dataclass(frozen=True)
class ClonedSteps:
    """Purposeful-bot decisions for behavior cloning: no behavior probability, no checkpoint."""

    decisions: tuple[Decision, ...]


@dataclass(frozen=True)
class PolicySteps:
    checkpoint: CheckpointId
    steps: tuple[PolicyStep, ...]

    @property
    def decisions(self) -> tuple[Decision, ...]:
        return tuple(step.decision for step in self.steps)


type Steps = ClonedSteps | PolicySteps


@dataclass(frozen=True)
class EpisodeGame:
    id: bytes
    game_seed: int
    policy_seed: int
    seat: int
    labels: PrivilegedLabels
    opponent: Opponent

    def __post_init__(self) -> None:
        if len(self.id) != spec().constants.EPISODE_ID_BYTES:
            raise ValueError("an episode id is EPISODE_ID_BYTES long")
        spec().name("seat", self.seat)


@dataclass(frozen=True)
class Episode:
    game: EpisodeGame
    steps: Steps
    end: EpisodeEnd

    def __post_init__(self) -> None:
        decisions = self.steps.decisions
        if not decisions:
            raise ValueError("an episode needs at least one decision")
        for row in range(1, len(decisions)):
            if decisions[row - 1].game_step >= decisions[row].game_step:
                raise ValueError(f"row {row} has a game_step that is not after the previous row's")

    @property
    def checkpoint(self) -> CheckpointId | None:
        return self.steps.checkpoint if isinstance(self.steps, PolicySteps) else None

    @property
    def policy_version(self) -> int | None:
        """None for behavior-cloning data."""
        checkpoint = self.checkpoint
        return None if checkpoint is None else checkpoint.policy_version
