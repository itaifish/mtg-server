"""The Experiment 1 steps (spec section 2): what each one runs, where, and what it may cost.

Expected costs for Steps 1 and 2 are the spec's table. Steps 3 to 6a use the toy gate's actor
speeds (0.354 purposeful cloning games and 1.0 self-play games per core-second, 100.6 and 105.1
decisions per seat) and the Step 2 rates of a g5.2xlarge with `torch.compile` on (5,470 trained
and 7,093 inferred decisions a second). Prices are Spot in us-east-2c on 2026-12-21 times the 1.1
margin: $0.6437 an hour for the g5.2xlarge and $0.2458 for each c8g.4xlarge, plus $0.045 an hour
for the NAT gateway. Both fleets bill for the whole step, which lasts as long as the slower of the
actors and the GPU. The learner and the inference service share the GPU, so PPO and the probes
are GPU-bound: 18.9 hours for 1M self-play games. A GPU group that falls back to On-Demand costs
about 1.5 times as much per hour. Cumulative caps come from the kill-rule report, so the gate
that refuses a step and the report that judges it read one table. The run arguments are the
command lines that the host units pass to `mtg-learner`, `mtg-bot infer` and `mtg-bot actor`.
"""

from __future__ import annotations

from dataclasses import dataclass
from enum import StrEnum
from types import MappingProxyType
from typing import Final

from mtg_eval.report.kill_rules import KILL, STEP_CAPS

from mtg_ops.stack import STACK, Fleet


class StepId(StrEnum):
    BUILD = "0"
    DEPLOY = "1"
    BENCH = "2"
    CLONE = "3"
    PPO_1M = "4"
    PPO_2M = "5"
    PROBES = "6a"
    EVAL = "6b"
    REPORT = "7"


class StepKind(StrEnum):
    """LOCAL runs on the Cloud Desktop. VERIFY checks the deployed stack and launches nothing."""

    LOCAL = "local"
    VERIFY = "verify"
    BENCH = "bench"
    TRAIN = "train"
    TEARDOWN = "teardown"


class Tag(StrEnum):
    BC_FINAL = "bc-final"
    MILESTONE_1M = "milestone-1M"
    MILESTONE_2M = "milestone-2M"


@dataclass(frozen=True)
class _Paths:
    mtg_bot: str = "/usr/local/bin/mtg-bot"
    runs: str = f"{STACK.data_dir}/runs"

    def checkpoints(self, run_id: str) -> str:
        return f"{self.runs}/{run_id}/checkpoints"

    def checkpoint(self, run_id: str, checkpoint_id: str) -> str:
        return f"{self.checkpoints(run_id)}/{checkpoint_id}"

    def s3_run(self, run_id: str) -> str:
        return f"runs/{run_id}"

    def s3_checkpoints(self, run_id: str) -> str:
        """The S3 prefix the GPU host pushes the run's checkpoint directory to."""
        return f"{self.s3_run(run_id)}/checkpoints"

    def s3_shards(self, run_id: str) -> str:
        """The S3 prefix the learner reads training shards from, and the only one it reads."""
        return f"{self.s3_run(run_id)}/shards/"

    def s3_progress(self, run_id: str) -> str:
        return f"{self.s3_run(run_id)}/progress.jsonl"

    def s3_ladder(self, run_id: str) -> str:
        """The S3 prefix of the run's ladder results and ratings, outside the shard prefix."""
        return f"{self.s3_run(run_id)}/ladder/"


PATHS: Final = _Paths()


@dataclass(frozen=True)
class _Runs:
    clone: str = "exp1-bc"
    main: str = "exp1-ppo"
    probe_prefix: str = "exp1-probe"
    games_per_proc: int = 128


RUNS: Final = _Runs()


@dataclass(frozen=True)
class WarmStart:
    """The checkpoint a training run starts from: a tag in another run."""

    run_id: str
    tag: Tag


@dataclass(frozen=True)
class _Ppo:
    """The PPO settings that size the actors' throttle. A throttled run passes `update_batch`
    to the learner, so the learner and the throttle read the same batch."""

    update_batch: int = 131_072
    # Each actor may hold this many update batches, split across the actors, as the toy gate
    # does. The learner then reads episodes well inside `ppo.max_lag`, and the paused actors
    # still leave a full update batch to read.
    unread_batches: int = 2


PPO: Final = _Ppo()


@dataclass(frozen=True)
class _GameRows:
    """The rows one game writes, which the throttle counts a game in flight as until the actor
    has finished a game. The toy gate's self-play stage wrote 102,492 rows over 498 games."""

    selfplay: int = 206
    # A probe records only the seat that plays the probe deck.
    probe: int = 103


GAME_ROWS: Final = _GameRows()


@dataclass(frozen=True)
class Throttle:
    """How far an actor of a PPO run may run ahead of the learner."""

    expected_game_rows: int

    def max_unread_rows(self, actors: int) -> int:
        return PPO.unread_batches * PPO.update_batch // actors


@dataclass(frozen=True)
class Training:
    run_id: str
    learner: tuple[str, ...]
    target_games: int
    actor: tuple[str, ...]
    warm_start: WarmStart | None = None
    opponent: WarmStart | None = None
    throttle: Throttle | None = None


@dataclass(frozen=True)
class Step:
    id: StepId
    title: str
    kind: StepKind
    expected_cost: float
    wall_hours: float
    fleets: MappingProxyType[Fleet, int]
    training: Training | None = None

    @property
    def cumulative_cap(self) -> float:
        """The most the run may have spent when this step ends, as kill rule K4 reads it."""
        return STEP_CAPS[self.id.value]

    @property
    def launches(self) -> bool:
        return any(count > 0 for count in self.fleets.values())


@dataclass(frozen=True)
class _Budget:
    hard_cap: float = KILL.hard_stop_dollars
    fixed_costs: float = 5.0


BUDGET: Final = _Budget()

_NO_FLEETS: Final = MappingProxyType(dict.fromkeys(Fleet, 0))
_TRAIN_FLEETS: Final = MappingProxyType({Fleet.GPU: 1, Fleet.BENCH_L40S: 0, Fleet.ACTORS: 2})
_BENCH_FLEETS: Final = MappingProxyType({Fleet.GPU: 1, Fleet.BENCH_L40S: 1, Fleet.ACTORS: 1})


@dataclass(frozen=True)
class _SelfPlay:
    """What the actors of a PPO run add to plain self-play (`bots/bot/src/reward.rs`,
    `bots/bot/scenarios/README.md`).

    A win is worth `1 - speed_bonus - life_bonus` plus the share of each bonus it earns, and a
    loss the negative, so a reward stays inside the value head's range. The speed bonus is small
    next to the base: a failed early all-in loses far more than the bonus gains.
    """

    # The whole bonus for a win on the winner's turn 2, none from its turn 8 on.
    speed_bonus: float = 0.10
    # In proportion to the winner's life lead over 20 life.
    life_bonus: float = 0.05
    # The share of self-play games that start from a scripted position.
    scenario_share: float = 0.15

    @property
    def reward_args(self) -> tuple[str, ...]:
        return ("--speed-bonus", str(self.speed_bonus), "--life-bonus", str(self.life_bonus))

    @property
    def scenario_args(self) -> tuple[str, ...]:
        return ("--scenario-share", str(self.scenario_share))


SELF_PLAY: Final = _SelfPlay()

_PURPOSEFUL: Final = ("--policy", "purposeful", "--games-per-proc", str(RUNS.games_per_proc))
_REMOTE: Final = ("--policy", "remote", "--games-per-proc", str(RUNS.games_per_proc))
# A probe plays one deck against a frozen opponent in fixed seat-cells, so it takes the reward
# and no scenario games.
_PROBE_ACTOR: Final = (*_REMOTE, *SELF_PLAY.reward_args)
_SELFPLAY_ACTOR: Final = (*_PROBE_ACTOR, *SELF_PLAY.scenario_args)
_PARITY: Final = ("--parity-binary", PATHS.mtg_bot)


@dataclass(frozen=True)
class _LearnerSettings:
    """`torch.compile` trains 1.33 times as many decisions a second on an A10G and 1.37 times on
    an L40S at batch 1,024 (Step 2). A run keeps the setting it started with, since the learner
    pins it in the run's `config.json`."""

    compile: bool = True


LEARNER: Final = _LearnerSettings()
_COMPILE: Final = ("--compile",) if LEARNER.compile else ()
_LEARNER_FLAGS: Final = (*_PARITY, *_COMPILE)
_SELFPLAY_THROTTLE: Final = Throttle(GAME_ROWS.selfplay)

# The player label prefix `mtg-bot` reads, as in `checkpoint:<checkpoint id>`.
CHECKPOINT_OPPONENT: Final = "checkpoint"

GAMES: Final = MappingProxyType({"1M": 1_000_000, "2M": 2_000_000, "probe": 200_000})

STEPS: Final = MappingProxyType(
    {
        step.id: step
        for step in (
            Step(
                StepId.BUILD,
                "Build, toy gate, oracle, leak and parity tests",
                StepKind.LOCAL,
                0.0,
                0.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.DEPLOY,
                "Check the deployed stack and the pushed images",
                StepKind.VERIFY,
                0.5,
                1.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.BENCH,
                "Benchmark learner and inference on L4 and L40S, actors on c8g",
                StepKind.BENCH,
                3.0,
                3.0,
                _BENCH_FLEETS,
            ),
            Step(
                StepId.CLONE,
                "Behavior cloning on 1M purposeful-bot games",
                StepKind.TRAIN,
                31.7,
                24.5,
                _TRAIN_FLEETS,
                Training(RUNS.clone, ("bc", *_LEARNER_FLAGS), GAMES["1M"], _PURPOSEFUL),
            ),
            Step(
                StepId.PPO_1M,
                "PPO from the clone to 1M self-play games",
                StepKind.TRAIN,
                24.5,
                18.9,
                _TRAIN_FLEETS,
                Training(
                    RUNS.main,
                    ("ppo", *_LEARNER_FLAGS),
                    GAMES["1M"],
                    _SELFPLAY_ACTOR,
                    warm_start=WarmStart(RUNS.clone, Tag.BC_FINAL),
                    throttle=_SELFPLAY_THROTTLE,
                ),
            ),
            Step(
                StepId.PPO_2M,
                "PPO from 1M to 2M self-play games",
                StepKind.TRAIN,
                24.5,
                18.9,
                _TRAIN_FLEETS,
                Training(
                    RUNS.main,
                    ("ppo", *_LEARNER_FLAGS),
                    GAMES["2M"],
                    _SELFPLAY_ACTOR,
                    throttle=_SELFPLAY_THROTTLE,
                ),
            ),
            Step(
                StepId.PROBES,
                "Eight probes of 200k games, warm-started from the milestones",
                StepKind.TRAIN,
                28.1,
                21.7,
                _TRAIN_FLEETS,
            ),
            Step(
                StepId.EVAL,
                "Uplift, probe and Elo evaluation games",
                StepKind.LOCAL,
                0.0,
                3.0,
                _NO_FLEETS,
            ),
            Step(
                StepId.REPORT,
                "Report, and scale the fleet to zero",
                StepKind.TEARDOWN,
                0.0,
                1.0,
                _NO_FLEETS,
            ),
        )
    }
)

STEP_ORDER: Final = tuple(STEPS)


@dataclass(frozen=True)
class Probe:
    """One best-response probe (spec section 1). `cells` are the seat-cells it plays."""

    name: str
    deck: str
    cells: tuple[str, ...]
    milestone: Tag


_STORM: Final = "ruby-storm"
_GORYOS: Final = "esper-goryos"


def _cell(play: str, draw: str) -> str:
    """A seat-cell as `mtg-bot actor --cell` reads it, `<play deck>/<draw deck>`."""
    return f"{play}/{draw}"


# The four seat-cells of the training runs, play deck first.
SEAT_CELLS: Final = tuple(
    _cell(play, draw) for play in (_STORM, _GORYOS) for draw in (_STORM, _GORYOS)
)

# The actor plays the probe in every seat of these cells that holds its deck, so a non-mirror
# probe lists both orders and a mirror probe lists its one cell.
_PROBE_SIDES: Final = (
    ("storm", _STORM, (_cell(_STORM, _GORYOS), _cell(_GORYOS, _STORM))),
    ("goryos", _GORYOS, (_cell(_GORYOS, _STORM), _cell(_STORM, _GORYOS))),
    ("storm-mirror", _STORM, (_cell(_STORM, _STORM),)),
    ("goryos-mirror", _GORYOS, (_cell(_GORYOS, _GORYOS),)),
)
_MILESTONE_NAMES: Final = MappingProxyType({Tag.MILESTONE_1M: "1m", Tag.MILESTONE_2M: "2m"})

PROBES: Final = tuple(
    Probe(f"{side}-{_MILESTONE_NAMES[milestone]}", deck, cells, milestone)
    for milestone in _MILESTONE_NAMES
    for side, deck, cells in _PROBE_SIDES
)


def probe_training(probe: Probe) -> Training:
    pilot = WarmStart(RUNS.main, probe.milestone)
    cells = [arg for cell in probe.cells for arg in ("--cell", cell)]
    actor = (*_PROBE_ACTOR, "--mode", "probe", "--probe-deck", probe.deck, *cells)
    return Training(
        run_id=f"{RUNS.probe_prefix}-{probe.name}",
        learner=("ppo", *_LEARNER_FLAGS),
        target_games=GAMES["probe"],
        actor=actor,
        warm_start=pilot,
        opponent=pilot,
        throttle=Throttle(GAME_ROWS.probe),
    )


def probe_opponent(checkpoint_id: str) -> tuple[str, ...]:
    """The actor flags that freeze a probe's opponent at `checkpoint_id`."""
    return ("--probe-opponent", f"{CHECKPOINT_OPPONENT}:{checkpoint_id}")


def actor_processes(fleets: MappingProxyType[Fleet, int]) -> int:
    """The `mtg-bot actor` processes a step runs across its actor hosts."""
    return fleets[Fleet.ACTORS] * STACK.actor_processes_per_host


def probe_cost(step: Step) -> float:
    return step.expected_cost / len(PROBES)
